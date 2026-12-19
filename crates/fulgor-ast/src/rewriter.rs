//! AST Table and Namespace Rewriting engine.

use fulgor_core::{Dialect, FulgorError, ProblemSpec};
use sqlparser::ast::{
    visit_expressions_mut, Assignment, Expr, FromTable, Function, FunctionArg, FunctionArgExpr,
    GroupByExpr, Ident, JoinConstraint, JoinOperator, ObjectName, OnInsert, Query, Select,
    SelectItem, SetExpr, Statement, TableFactor, TableWithJoins, Value, Values, WindowType, With,
};
use std::collections::HashSet;
use std::ops::ControlFlow;

use crate::firewall::{get_parser_dialect, inspect_statement, AnalysisResult};
use crate::parse::parse_sql;
use crate::pre_lexer::sanitize_sql;
use crate::verified_sql::VerifiedSql;

/// Analyzes, sanitizes, firewalls, and rewrites SQL into a `VerifiedSql` statement.
pub fn verify_and_rewrite(
    raw_sql: &str,
    problem: &ProblemSpec,
    dialect: Dialect,
    schema_namespace: &str,
) -> Result<(VerifiedSql, AnalysisResult), FulgorError> {
    // 1. Pre-lexer: strip vendor-specific non-SQL lines like T-SQL 'GO'
    let sanitized = sanitize_sql(raw_sql);

    // 2. Parse into AST
    let parser_dialect = get_parser_dialect(dialect);
    let mut statements = parse_sql(&*parser_dialect, &sanitized)
        .map_err(|e| FulgorError::SyntaxError(format!("SQL parse error: {e}")))?;

    // 3. Single statement invariant
    if statements.is_empty() {
        return Err(FulgorError::SyntaxError("Empty submission".to_string()));
    }
    if statements.len() > 1 {
        return Err(FulgorError::SecurityViolation(
            "Multiple statements in a single submission are strictly prohibited.".to_string(),
        ));
    }

    let stmt = &mut statements[0];

    // 4. Semantic firewall inspection & anti-hardcoding check
    let analysis = inspect_statement(stmt, problem)?;

    // 5. AST table renaming / namespace injection with CTE exclusion and table-case canonicalization
    let empty_ctes = HashSet::new();
    rewrite_statement_tables(
        stmt,
        dialect,
        schema_namespace,
        &problem.allowed_tables,
        &empty_ctes,
    );

    Ok((VerifiedSql::new(render_statement(stmt)), analysis))
}

/// Rewrites a trusted, author-written query (a DML problem's verification query) into the
/// sandbox namespace, exactly like a submission's tables are rewritten.
///
/// The student firewall is skipped because the problem's mode is DML while this statement is a
/// SELECT, but the statement must still be a single read-only query.
pub fn rewrite_trusted_query(
    raw_sql: &str,
    problem: &ProblemSpec,
    dialect: Dialect,
    schema_namespace: &str,
) -> Result<VerifiedSql, FulgorError> {
    let sanitized = sanitize_sql(raw_sql);
    let parser_dialect = get_parser_dialect(dialect);
    let mut statements = parse_sql(&*parser_dialect, &sanitized).map_err(|e| {
        FulgorError::ConfigurationError(format!("Verification query parse error: {e}"))
    })?;
    let [stmt] = statements.as_mut_slice() else {
        return Err(FulgorError::ConfigurationError(
            "Verification query must be exactly one statement".to_string(),
        ));
    };
    if !matches!(stmt, Statement::Query(_)) {
        return Err(FulgorError::ConfigurationError(
            "Verification query must be a SELECT".to_string(),
        ));
    }

    let empty_ctes = HashSet::new();
    rewrite_statement_tables(
        stmt,
        dialect,
        schema_namespace,
        &problem.allowed_tables,
        &empty_ctes,
    );
    Ok(VerifiedSql::new(render_statement(stmt)))
}

fn render_statement(stmt: &mut Statement) -> String {
    // sqlparser 0.44 unescapes national strings while parsing but its Display
    // implementation does not escape their quotes when rendering them.
    //
    // It also renders a subquery after ANY/ALL with two pairs of parentheses, which PostgreSQL
    // reads as a scalar subquery. The visitor goes bottom-up, so the subquery is final here and
    // can be replaced with its own text, leaving only the pair that ANY/ALL adds.
    let _: ControlFlow<()> = visit_expressions_mut(stmt, |expr| {
        match expr {
            Expr::Value(Value::NationalStringLiteral(value)) if value.contains('\'') => {
                *value = value.replace('\'', "''");
            }
            Expr::AnyOp { right, .. } | Expr::AllOp { right, .. } => {
                if let Expr::Subquery(query) = right.as_ref() {
                    **right = Expr::Identifier(Ident::new(query.to_string()));
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    });
    stmt.to_string()
}

struct RewriteCtx<'a> {
    dialect: Dialect,
    schema_namespace: &'a str,
    allowed_tables: &'a [String],
}

fn rewrite_statement_tables(
    stmt: &mut Statement,
    dialect: Dialect,
    schema_namespace: &str,
    allowed_tables: &[String],
    ctes: &HashSet<String>,
) {
    let ctx = RewriteCtx {
        dialect,
        schema_namespace,
        allowed_tables,
    };
    rewrite_stmt_inner(&ctx, stmt, ctes);
}

fn rewrite_stmt_inner(ctx: &RewriteCtx<'_>, stmt: &mut Statement, ctes: &HashSet<String>) {
    match stmt {
        Statement::Query(query) => rewrite_query_tables(ctx, query, ctes),
        Statement::Insert {
            table_name,
            source,
            partitioned,
            on,
            returning,
            ..
        } => {
            rewrite_object_name(ctx, table_name, ctes);
            if let Some(src) = source {
                rewrite_query_tables(ctx, src, ctes);
            }
            if let Some(parts) = partitioned {
                for expr in parts {
                    rewrite_expr_tables(ctx, expr, ctes);
                }
            }
            if let Some(on_insert) = on {
                rewrite_on_insert(ctx, on_insert, ctes);
            }
            if let Some(ret) = returning {
                for item in ret {
                    rewrite_select_item(ctx, item, ctes);
                }
            }
        }
        Statement::Update {
            table,
            assignments,
            from,
            selection,
            returning,
        } => {
            rewrite_table_with_joins(ctx, table, ctes);
            for a in assignments {
                rewrite_assignment(ctx, a, ctes);
            }
            if let Some(from_twj) = from {
                rewrite_table_with_joins(ctx, from_twj, ctes);
            }
            if let Some(sel) = selection {
                rewrite_expr_tables(ctx, sel, ctes);
            }
            if let Some(ret) = returning {
                for item in ret {
                    rewrite_select_item(ctx, item, ctes);
                }
            }
        }
        Statement::Delete {
            from,
            using,
            selection,
            returning,
            order_by,
            limit,
            ..
        } => {
            let from_tables = match from {
                FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => tables,
            };
            for t in from_tables {
                rewrite_table_with_joins(ctx, t, ctes);
            }
            if let Some(using_tables) = using {
                for t in using_tables {
                    rewrite_table_with_joins(ctx, t, ctes);
                }
            }
            if let Some(sel) = selection {
                rewrite_expr_tables(ctx, sel, ctes);
            }
            if let Some(ret) = returning {
                for item in ret {
                    rewrite_select_item(ctx, item, ctes);
                }
            }
            for ob in order_by {
                rewrite_expr_tables(ctx, &mut ob.expr, ctes);
            }
            if let Some(lim) = limit {
                rewrite_expr_tables(ctx, lim, ctes);
            }
        }
        _ => {}
    }
}

fn rewrite_on_insert(ctx: &RewriteCtx<'_>, on_insert: &mut OnInsert, ctes: &HashSet<String>) {
    match on_insert {
        OnInsert::DuplicateKeyUpdate(assignments) => {
            for a in assignments {
                rewrite_assignment(ctx, a, ctes);
            }
        }
        OnInsert::OnConflict(on_conflict) => {
            if let sqlparser::ast::OnConflictAction::DoUpdate(do_update) = &mut on_conflict.action {
                for a in &mut do_update.assignments {
                    rewrite_assignment(ctx, a, ctes);
                }
                if let Some(sel) = &mut do_update.selection {
                    rewrite_expr_tables(ctx, sel, ctes);
                }
            }
        }
        _ => {}
    }
}

fn rewrite_assignment(ctx: &RewriteCtx<'_>, a: &mut Assignment, ctes: &HashSet<String>) {
    rewrite_expr_tables(ctx, &mut a.value, ctes);
}

fn rewrite_query_tables(ctx: &RewriteCtx<'_>, query: &mut Query, parent_ctes: &HashSet<String>) {
    let mut local_ctes = parent_ctes.clone();
    if let Some(With { cte_tables, .. }) = &mut query.with {
        for cte in cte_tables {
            // Register CTE name before recursing to support recursive & chained CTEs
            local_ctes.insert(cte.alias.name.value.to_ascii_lowercase());
            rewrite_query_tables(ctx, &mut cte.query, &local_ctes);
        }
    }
    rewrite_set_expr_tables(ctx, &mut query.body, &local_ctes);
    for ob in &mut query.order_by {
        rewrite_expr_tables(ctx, &mut ob.expr, &local_ctes);
    }
    if let Some(lim) = &mut query.limit {
        rewrite_expr_tables(ctx, lim, &local_ctes);
    }
    for lb in &mut query.limit_by {
        rewrite_expr_tables(ctx, lb, &local_ctes);
    }
    if let Some(off) = &mut query.offset {
        rewrite_expr_tables(ctx, &mut off.value, &local_ctes);
    }
}

fn rewrite_set_expr_tables(ctx: &RewriteCtx<'_>, expr: &mut SetExpr, ctes: &HashSet<String>) {
    match expr {
        SetExpr::Select(select) => rewrite_select(ctx, select, ctes),
        SetExpr::SetOperation { left, right, .. } => {
            rewrite_set_expr_tables(ctx, left, ctes);
            rewrite_set_expr_tables(ctx, right, ctes);
        }
        SetExpr::Query(sub) => {
            rewrite_query_tables(ctx, sub, ctes);
        }
        SetExpr::Values(Values { rows, .. }) => {
            for row in rows {
                for e in row {
                    rewrite_expr_tables(ctx, e, ctes);
                }
            }
        }
        SetExpr::Insert(stmt) | SetExpr::Update(stmt) => {
            rewrite_stmt_inner(ctx, stmt, ctes);
        }
        SetExpr::Table(t) => {
            if let Some(name) = t.table_name.take() {
                let lower = name.to_ascii_lowercase();
                if ctes.contains(&lower) {
                    t.table_name = Some(name);
                } else {
                    let canonical = canonicalize_table_name(ctx.allowed_tables, name);
                    if ctx.dialect != Dialect::Sqlite {
                        t.schema_name = Some(ctx.schema_namespace.to_string());
                    }
                    t.table_name = Some(canonical);
                }
            }
        }
    }
}

fn rewrite_select(ctx: &RewriteCtx<'_>, select: &mut Select, ctes: &HashSet<String>) {
    if let Some(top) = &mut select.top {
        if let Some(sqlparser::ast::TopQuantity::Expr(e)) = &mut top.quantity {
            rewrite_expr_tables(ctx, e, ctes);
        }
    }
    for item in &mut select.projection {
        rewrite_select_item(ctx, item, ctes);
    }
    for twj in &mut select.from {
        rewrite_table_with_joins(ctx, twj, ctes);
    }
    for lv in &mut select.lateral_views {
        rewrite_expr_tables(ctx, &mut lv.lateral_view, ctes);
    }
    if let Some(sel) = &mut select.selection {
        rewrite_expr_tables(ctx, sel, ctes);
    }
    if let GroupByExpr::Expressions(exprs) = &mut select.group_by {
        for e in exprs {
            rewrite_expr_tables(ctx, e, ctes);
        }
    }
    for e in &mut select.cluster_by {
        rewrite_expr_tables(ctx, e, ctes);
    }
    for e in &mut select.distribute_by {
        rewrite_expr_tables(ctx, e, ctes);
    }
    for e in &mut select.sort_by {
        rewrite_expr_tables(ctx, e, ctes);
    }
    if let Some(hav) = &mut select.having {
        rewrite_expr_tables(ctx, hav, ctes);
    }
    if let Some(qual) = &mut select.qualify {
        rewrite_expr_tables(ctx, qual, ctes);
    }
    for nw in &mut select.named_window {
        rewrite_window_spec(ctx, &mut nw.1, ctes);
    }
}

fn rewrite_select_item(ctx: &RewriteCtx<'_>, item: &mut SelectItem, ctes: &HashSet<String>) {
    match item {
        SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
            rewrite_expr_tables(ctx, expr, ctes);
        }
        SelectItem::QualifiedWildcard(_, _) | SelectItem::Wildcard(_) => {}
    }
}

fn rewrite_table_with_joins(
    ctx: &RewriteCtx<'_>,
    twj: &mut TableWithJoins,
    ctes: &HashSet<String>,
) {
    rewrite_table_factor(ctx, &mut twj.relation, ctes);
    for join in &mut twj.joins {
        rewrite_table_factor(ctx, &mut join.relation, ctes);
        match &mut join.join_operator {
            JoinOperator::Inner(c)
            | JoinOperator::LeftOuter(c)
            | JoinOperator::RightOuter(c)
            | JoinOperator::FullOuter(c)
            | JoinOperator::LeftSemi(c)
            | JoinOperator::RightSemi(c)
            | JoinOperator::LeftAnti(c)
            | JoinOperator::RightAnti(c) => {
                if let JoinConstraint::On(expr) = c {
                    rewrite_expr_tables(ctx, expr, ctes);
                }
            }
            JoinOperator::CrossJoin | JoinOperator::CrossApply | JoinOperator::OuterApply => {}
        }
    }
}

fn rewrite_table_factor(ctx: &RewriteCtx<'_>, tf: &mut TableFactor, ctes: &HashSet<String>) {
    match tf {
        TableFactor::Table {
            name,
            args,
            with_hints,
            version,
            ..
        } => {
            if let Some(fn_args) = args {
                for a in fn_args {
                    rewrite_function_arg(ctx, a, ctes);
                }
            } else {
                rewrite_object_name(ctx, name, ctes);
            }
            for hint in with_hints {
                rewrite_expr_tables(ctx, hint, ctes);
            }
            if let Some(sqlparser::ast::TableVersion::ForSystemTimeAsOf(e)) = version {
                rewrite_expr_tables(ctx, e, ctes);
            }
        }
        TableFactor::Derived { subquery, .. } => {
            rewrite_query_tables(ctx, subquery, ctes);
        }
        TableFactor::Function { args, .. } => {
            for a in args {
                rewrite_function_arg(ctx, a, ctes);
            }
        }
        TableFactor::TableFunction { expr, .. } => {
            rewrite_expr_tables(ctx, expr, ctes);
        }
        TableFactor::UNNEST { array_exprs, .. } => {
            for expr in array_exprs {
                rewrite_expr_tables(ctx, expr, ctes);
            }
        }
        TableFactor::JsonTable { json_expr, .. } => {
            rewrite_expr_tables(ctx, json_expr, ctes);
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            rewrite_table_with_joins(ctx, table_with_joins, ctes);
        }
        TableFactor::Pivot {
            table,
            aggregate_function,
            ..
        } => {
            rewrite_table_factor(ctx, table, ctes);
            rewrite_expr_tables(ctx, aggregate_function, ctes);
        }
        TableFactor::Unpivot { table, .. } => {
            rewrite_table_factor(ctx, table, ctes);
        }
    }
}

fn rewrite_function(ctx: &RewriteCtx<'_>, func: &mut Function, ctes: &HashSet<String>) {
    for arg in &mut func.args {
        rewrite_function_arg(ctx, arg, ctes);
    }
    if let Some(filter) = &mut func.filter {
        rewrite_expr_tables(ctx, filter, ctes);
    }
    if let Some(WindowType::WindowSpec(spec)) = &mut func.over {
        rewrite_window_spec(ctx, spec, ctes);
    }
    for ob in &mut func.order_by {
        rewrite_expr_tables(ctx, &mut ob.expr, ctes);
    }
}

fn rewrite_function_arg(ctx: &RewriteCtx<'_>, arg: &mut FunctionArg, ctes: &HashSet<String>) {
    let arg_expr = match arg {
        FunctionArg::Named { arg, .. } | FunctionArg::Unnamed(arg) => arg,
    };
    if let FunctionArgExpr::Expr(expr) = arg_expr {
        rewrite_expr_tables(ctx, expr, ctes);
    }
}

fn rewrite_window_spec(
    ctx: &RewriteCtx<'_>,
    spec: &mut sqlparser::ast::WindowSpec,
    ctes: &HashSet<String>,
) {
    for expr in &mut spec.partition_by {
        rewrite_expr_tables(ctx, expr, ctes);
    }
    for ob in &mut spec.order_by {
        rewrite_expr_tables(ctx, &mut ob.expr, ctes);
    }
}

fn rewrite_expr_tables(ctx: &RewriteCtx<'_>, expr: &mut Expr, ctes: &HashSet<String>) {
    match expr {
        Expr::Subquery(subquery)
        | Expr::Exists { subquery, .. }
        | Expr::ArraySubquery(subquery) => {
            rewrite_query_tables(ctx, subquery, ctes);
        }
        Expr::InSubquery {
            expr: inner,
            subquery,
            ..
        } => {
            rewrite_expr_tables(ctx, inner, ctes);
            rewrite_query_tables(ctx, subquery, ctes);
        }
        Expr::Function(func) => {
            rewrite_function(ctx, func, ctes);
        }
        Expr::AggregateExpressionWithFilter { expr, filter } => {
            rewrite_expr_tables(ctx, expr, ctes);
            rewrite_expr_tables(ctx, filter, ctes);
        }
        Expr::BinaryOp { left, right, .. }
        | Expr::JsonAccess { left, right, .. }
        | Expr::AnyOp { left, right, .. }
        | Expr::AllOp { left, right, .. } => {
            rewrite_expr_tables(ctx, left, ctes);
            rewrite_expr_tables(ctx, right, ctes);
        }
        Expr::IsDistinctFrom(l, r) | Expr::IsNotDistinctFrom(l, r) => {
            rewrite_expr_tables(ctx, l, ctes);
            rewrite_expr_tables(ctx, r, ctes);
        }
        Expr::UnaryOp { expr: inner, .. }
        | Expr::Nested(inner)
        | Expr::IsNull(inner)
        | Expr::IsNotNull(inner)
        | Expr::IsTrue(inner)
        | Expr::IsNotTrue(inner)
        | Expr::IsFalse(inner)
        | Expr::IsNotFalse(inner)
        | Expr::IsUnknown(inner)
        | Expr::IsNotUnknown(inner)
        | Expr::Cast { expr: inner, .. }
        | Expr::TryCast { expr: inner, .. }
        | Expr::SafeCast { expr: inner, .. }
        | Expr::Convert { expr: inner, .. }
        | Expr::Extract { expr: inner, .. }
        | Expr::Ceil { expr: inner, .. }
        | Expr::Floor { expr: inner, .. }
        | Expr::Collate { expr: inner, .. }
        | Expr::CompositeAccess { expr: inner, .. }
        | Expr::Named { expr: inner, .. }
        | Expr::OuterJoin(inner) => {
            rewrite_expr_tables(ctx, inner, ctes);
        }
        Expr::AtTimeZone { timestamp, .. } => {
            rewrite_expr_tables(ctx, timestamp, ctes);
        }
        Expr::Position { expr, r#in } => {
            rewrite_expr_tables(ctx, expr, ctes);
            rewrite_expr_tables(ctx, r#in, ctes);
        }
        Expr::Substring {
            expr,
            substring_from,
            substring_for,
            ..
        } => {
            rewrite_expr_tables(ctx, expr, ctes);
            if let Some(f) = substring_from {
                rewrite_expr_tables(ctx, f, ctes);
            }
            if let Some(l) = substring_for {
                rewrite_expr_tables(ctx, l, ctes);
            }
        }
        Expr::Trim {
            expr,
            trim_what,
            trim_characters,
            ..
        } => {
            rewrite_expr_tables(ctx, expr, ctes);
            if let Some(w) = trim_what {
                rewrite_expr_tables(ctx, w, ctes);
            }
            if let Some(chars) = trim_characters {
                for c in chars {
                    rewrite_expr_tables(ctx, c, ctes);
                }
            }
        }
        Expr::Overlay {
            expr,
            overlay_what,
            overlay_from,
            overlay_for,
        } => {
            rewrite_expr_tables(ctx, expr, ctes);
            rewrite_expr_tables(ctx, overlay_what, ctes);
            rewrite_expr_tables(ctx, overlay_from, ctes);
            if let Some(f) = overlay_for {
                rewrite_expr_tables(ctx, f, ctes);
            }
        }
        Expr::Between {
            expr, low, high, ..
        } => {
            rewrite_expr_tables(ctx, expr, ctes);
            rewrite_expr_tables(ctx, low, ctes);
            rewrite_expr_tables(ctx, high, ctes);
        }
        Expr::InList { expr, list, .. } => {
            rewrite_expr_tables(ctx, expr, ctes);
            for item in list {
                rewrite_expr_tables(ctx, item, ctes);
            }
        }
        Expr::InUnnest {
            expr, array_expr, ..
        } => {
            rewrite_expr_tables(ctx, expr, ctes);
            rewrite_expr_tables(ctx, array_expr, ctes);
        }
        Expr::Like { expr, pattern, .. }
        | Expr::ILike { expr, pattern, .. }
        | Expr::SimilarTo { expr, pattern, .. }
        | Expr::RLike { expr, pattern, .. } => {
            rewrite_expr_tables(ctx, expr, ctes);
            rewrite_expr_tables(ctx, pattern, ctes);
        }
        Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            if let Some(op) = operand {
                rewrite_expr_tables(ctx, op, ctes);
            }
            for c in conditions {
                rewrite_expr_tables(ctx, c, ctes);
            }
            for r in results {
                rewrite_expr_tables(ctx, r, ctes);
            }
            if let Some(el) = else_result {
                rewrite_expr_tables(ctx, el, ctes);
            }
        }
        Expr::ListAgg(la) => {
            rewrite_expr_tables(ctx, &mut la.expr, ctes);
            if let Some(sep) = &mut la.separator {
                rewrite_expr_tables(ctx, sep, ctes);
            }
            for ob in &mut la.within_group {
                rewrite_expr_tables(ctx, &mut ob.expr, ctes);
            }
        }
        Expr::ArrayAgg(aa) => {
            rewrite_expr_tables(ctx, &mut aa.expr, ctes);
            if let Some(obs) = &mut aa.order_by {
                for ob in obs {
                    rewrite_expr_tables(ctx, &mut ob.expr, ctes);
                }
            }
            if let Some(lim) = &mut aa.limit {
                rewrite_expr_tables(ctx, lim, ctes);
            }
        }
        Expr::Tuple(exprs) | Expr::Struct { values: exprs, .. } => {
            for e in exprs {
                rewrite_expr_tables(ctx, e, ctes);
            }
        }
        Expr::GroupingSets(sets) | Expr::Cube(sets) | Expr::Rollup(sets) => {
            for group in sets {
                for e in group {
                    rewrite_expr_tables(ctx, e, ctes);
                }
            }
        }
        Expr::Array(arr) => {
            for e in &mut arr.elem {
                rewrite_expr_tables(ctx, e, ctes);
            }
        }
        Expr::ArrayIndex { obj, indexes } => {
            rewrite_expr_tables(ctx, obj, ctes);
            for idx in indexes {
                rewrite_expr_tables(ctx, idx, ctes);
            }
        }
        Expr::MapAccess { column, keys } => {
            rewrite_expr_tables(ctx, column, ctes);
            for k in keys {
                rewrite_expr_tables(ctx, k, ctes);
            }
        }
        Expr::Interval(iv) => {
            rewrite_expr_tables(ctx, &mut iv.value, ctes);
        }
        Expr::Identifier(_)
        | Expr::CompoundIdentifier(_)
        | Expr::Value(_)
        | Expr::IntroducedString { .. }
        | Expr::TypedString { .. }
        | Expr::MatchAgainst { .. }
        | Expr::Wildcard
        | Expr::QualifiedWildcard(_) => {}
    }
}

fn canonicalize_table_name(allowed_tables: &[String], table_str: String) -> String {
    allowed_tables
        .iter()
        .find(|t| t.eq_ignore_ascii_case(&table_str))
        .cloned()
        .unwrap_or(table_str)
}

fn rewrite_object_name(ctx: &RewriteCtx<'_>, name: &mut ObjectName, ctes: &HashSet<String>) {
    if let Some(table_ident) = name.0.pop() {
        if ctes.contains(&table_ident.value.to_ascii_lowercase()) {
            name.0 = vec![table_ident];
            return;
        }
        let canonical_table = canonicalize_table_name(ctx.allowed_tables, table_ident.value);

        match ctx.dialect {
            Dialect::Sqlite => {
                name.0 = vec![Ident::new(canonical_table)];
            }
            Dialect::Mssql | Dialect::Postgres | Dialect::Mysql => {
                name.0 = vec![
                    Ident::new(ctx.schema_namespace),
                    Ident::new(canonical_table),
                ];
            }
        }
    }
}
