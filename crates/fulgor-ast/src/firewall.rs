//! Semantic firewall and static security analyzer.

use fulgor_core::{Dialect, FulgorError, ProblemMode, ProblemSpec};
use sqlparser::ast::{
    Assignment, Expr, FromTable, Function, FunctionArg, FunctionArgExpr, GroupByExpr,
    JoinConstraint, JoinOperator, ObjectName, OnInsert, OrderByExpr, Query, Select, SelectItem,
    SetExpr, Statement, TableFactor, TableWithJoins, Values, WindowType, With,
};
use sqlparser::dialect::{MsSqlDialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect};
use std::collections::HashSet;

/// Dialect-specific banned procedures and functions.
const BANNED_PROCEDURES: &[&str] = &[
    "xp_cmdshell",
    "sp_configure",
    "sp_oacreate",
    "sp_oamethod",
    "sp_execute_external_script",
    "openrowset",
    "opendatasource",
    "openquery",
    "fn_my_permissions",
    "pwdcompare",
    "pwdencrypt",
    "pg_sleep",
    "pg_read_file",
    "pg_read_binary_file",
    "pg_ls_dir",
    "pg_stat_file",
    "lo_import",
    "lo_export",
    "dblink",
    "load_file",
    "benchmark",
    "sleep",
    "load_extension",
    "randomblob",
];

/// Banned administrative, control-flow and file output keywords (matched on token sequences).
const BANNED_KEYWORDS: &[&str] = &[
    "SHUTDOWN",
    "RECONFIGURE",
    "KILL",
    "WAITFOR",
    "DBCC",
    "BULK INSERT",
    "INTO OUTFILE",
    "INTO DUMPFILE",
    "ATTACH DATABASE",
    "ATTACH",
    "DETACH",
    "PRAGMA",
];

/// Result of static AST inspection.
#[derive(Debug, Clone)]
pub struct AnalysisResult {
    pub ast_fingerprint: u64,
    pub referenced_tables: HashSet<String>,
}

/// Chooses the appropriate parser dialect for `sqlparser`.
#[must_use]
pub fn get_parser_dialect(dialect: Dialect) -> Box<dyn sqlparser::dialect::Dialect> {
    match dialect {
        Dialect::Mssql => Box::new(MsSqlDialect {}),
        Dialect::Postgres => Box::new(PostgreSqlDialect {}),
        Dialect::Mysql => Box::new(MySqlDialect {}),
        Dialect::Sqlite => Box::new(SQLiteDialect {}),
    }
}

#[derive(Default)]
struct AstCollectContext {
    referenced_tables: HashSet<String>,
    called_functions: HashSet<String>,
    schema_violation: Option<String>,
}

/// Inspects a parsed statement against problem security invariants and pedagogical rules.
pub fn inspect_statement(
    stmt: &mut Statement,
    problem: &ProblemSpec,
) -> Result<AnalysisResult, FulgorError> {
    // 1. Enforce statement type matches problem mode
    match problem.mode {
        ProblemMode::QueryOnly => {
            if !matches!(stmt, Statement::Query(_)) {
                return Err(FulgorError::SecurityViolation(
                    "Problem requires a read-only query (SELECT / CTE), but a non-query statement was submitted."
                        .to_string(),
                ));
            }
        }
        ProblemMode::DmlMutation => {
            if !matches!(
                stmt,
                Statement::Insert { .. } | Statement::Update { .. } | Statement::Delete { .. }
            ) {
                return Err(FulgorError::SecurityViolation(
                    "Problem requires a DML mutation statement (INSERT, UPDATE, or DELETE)."
                        .to_string(),
                ));
            }
        }
    }

    if let Statement::Query(query) = stmt {
        if query_has_select_into(query) {
            return Err(FulgorError::SecurityViolation(
                "SELECT INTO is prohibited in sandbox queries.".to_string(),
            ));
        }
    }

    // 2. Recursively collect referenced physical tables, functions, and cross-schema attempts
    let mut ctx = AstCollectContext::default();
    let empty_ctes = HashSet::new();
    collect_from_statement(stmt, &empty_ctes, &mut ctx);

    if let Some(reason) = ctx.schema_violation {
        return Err(FulgorError::SecurityViolation(reason));
    }

    // 3. Anti-hardcoding check: must reference at least one real table
    if ctx.referenced_tables.is_empty() {
        return Err(FulgorError::SecurityViolation(
            "Query does not reference any database tables (constant/hardcoded answers are prohibited)."
                .to_string(),
        ));
    }

    // 4. Allowed tables whitelisting
    if !problem.allowed_tables.is_empty() {
        let allowed_lower: HashSet<String> = problem
            .allowed_tables
            .iter()
            .map(|t| t.to_ascii_lowercase())
            .collect();

        for table in &ctx.referenced_tables {
            if !allowed_lower.contains(&table.to_ascii_lowercase()) {
                return Err(FulgorError::SecurityViolation(format!(
                    "Access to table '{table}' is prohibited for this problem. Allowed tables: {:?}",
                    problem.allowed_tables
                )));
            }
        }
    }

    // 5. Check banned procedures & functions via AST function inventory
    for proc in BANNED_PROCEDURES {
        if ctx.called_functions.contains(*proc) {
            return Err(FulgorError::SecurityViolation(format!(
                "Execution of procedure or function '{proc}' is prohibited."
            )));
        }
    }

    // 6. Check banned administrative keywords outside string literals / quoted identifiers / comments
    let sql_text = stmt.to_string();
    let tokens = extract_sql_words_outside_literals(&sql_text);

    for banned in BANNED_KEYWORDS {
        if token_sequence_matches(&tokens, banned) {
            return Err(FulgorError::SecurityViolation(format!(
                "Command '{banned}' is strictly prohibited."
            )));
        }
    }

    // 7. Check problem-specific forbidden keywords outside literals
    if !problem.forbidden_ast_keywords.is_empty() {
        for forbidden in &problem.forbidden_ast_keywords {
            if token_sequence_matches(&tokens, forbidden)
                || ctx
                    .called_functions
                    .contains(&forbidden.to_ascii_lowercase())
            {
                return Err(FulgorError::SecurityViolation(format!(
                    "Use of keyword '{forbidden}' is forbidden by the problem constraints."
                )));
            }
        }
    }

    // Compute structural AST fingerprint for anti-plagiarism
    let ast_fingerprint = compute_ast_fingerprint_from_stmt(stmt);
    Ok(AnalysisResult {
        ast_fingerprint,
        referenced_tables: ctx.referenced_tables,
    })
}

fn token_sequence_matches(tokens: &[String], keyword_phrase: &str) -> bool {
    let kw_parts: Vec<String> = keyword_phrase
        .split_whitespace()
        .map(|s| s.to_ascii_uppercase())
        .collect();
    if kw_parts.is_empty() || tokens.len() < kw_parts.len() {
        return false;
    }
    tokens
        .windows(kw_parts.len())
        .any(|w| w == kw_parts.as_slice())
}

/// Extracts uppercase SQL keyword/identifier tokens outside `'...'` strings, quoted
/// identifiers (`"..."`, `[...]`, `` `...` ``), `--` line comments, and `/* ... */` block comments.
fn extract_sql_words_outside_literals(sql: &str) -> Vec<String> {
    let bytes = sql.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];

        // Skip single-quoted string literals (handling '' escape)
        if b == b'\'' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            continue;
        }

        // Skip double-quoted identifiers
        if b == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'"' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            continue;
        }

        // Skip backtick identifiers
        if b == b'`' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'`' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'`' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            continue;
        }

        // Skip bracketed identifiers [...]
        if b == b'[' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b']' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b']' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            continue;
        }

        // Skip -- comments
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Skip /* ... */ comments
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }

        // Collect word tokens
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if let Ok(word) = std::str::from_utf8(&bytes[start..i]) {
                tokens.push(word.to_ascii_uppercase());
            }
            continue;
        }

        i += 1;
    }

    tokens
}

fn record_table_name(name: &ObjectName, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    if name.0.len() > 1 {
        if ctx.schema_violation.is_none() {
            ctx.schema_violation = Some(format!(
                "Qualified or cross-schema table reference '{name}' is prohibited."
            ));
        }
        return;
    }
    if let Some(ident) = name.0.last() {
        let lower = ident.value.to_ascii_lowercase();
        if !ctes.contains(&lower) {
            ctx.referenced_tables.insert(ident.value.clone());
        }
    }
}

fn record_function_name(name: &ObjectName, ctx: &mut AstCollectContext) {
    if let Some(last) = name.0.last() {
        ctx.called_functions.insert(last.value.to_ascii_lowercase());
    }
    ctx.called_functions
        .insert(name.to_string().to_ascii_lowercase());
}

fn collect_from_statement(stmt: &Statement, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    match stmt {
        Statement::Query(query) => collect_from_query(query, ctes, ctx),
        Statement::Insert {
            table_name,
            source,
            partitioned,
            on,
            returning,
            ..
        } => {
            record_table_name(table_name, ctes, ctx);
            if let Some(src) = source {
                collect_from_query(src, ctes, ctx);
            }
            if let Some(parts) = partitioned {
                for expr in parts {
                    collect_from_expr(expr, ctes, ctx);
                }
            }
            if let Some(on_insert) = on {
                collect_from_on_insert(on_insert, ctes, ctx);
            }
            if let Some(ret) = returning {
                for item in ret {
                    collect_from_select_item(item, ctes, ctx);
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
            collect_from_table_with_joins(table, ctes, ctx);
            for a in assignments {
                collect_from_assignment(a, ctes, ctx);
            }
            if let Some(from_twj) = from {
                collect_from_table_with_joins(from_twj, ctes, ctx);
            }
            if let Some(expr) = selection {
                collect_from_expr(expr, ctes, ctx);
            }
            if let Some(ret) = returning {
                for item in ret {
                    collect_from_select_item(item, ctes, ctx);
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
                collect_from_table_with_joins(t, ctes, ctx);
            }
            if let Some(using_tables) = using {
                for t in using_tables {
                    collect_from_table_with_joins(t, ctes, ctx);
                }
            }
            if let Some(expr) = selection {
                collect_from_expr(expr, ctes, ctx);
            }
            if let Some(ret) = returning {
                for item in ret {
                    collect_from_select_item(item, ctes, ctx);
                }
            }
            for ob in order_by {
                collect_from_order_by(ob, ctes, ctx);
            }
            if let Some(lim) = limit {
                collect_from_expr(lim, ctes, ctx);
            }
        }
        _ => {}
    }
}

fn collect_from_on_insert(
    on_insert: &OnInsert,
    ctes: &HashSet<String>,
    ctx: &mut AstCollectContext,
) {
    match on_insert {
        OnInsert::DuplicateKeyUpdate(assignments) => {
            for a in assignments {
                collect_from_assignment(a, ctes, ctx);
            }
        }
        OnInsert::OnConflict(on_conflict) => {
            if let sqlparser::ast::OnConflictAction::DoUpdate(do_update) = &on_conflict.action {
                for a in &do_update.assignments {
                    collect_from_assignment(a, ctes, ctx);
                }
                if let Some(sel) = &do_update.selection {
                    collect_from_expr(sel, ctes, ctx);
                }
            }
        }
        _ => {}
    }
}

fn collect_from_assignment(a: &Assignment, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    collect_from_expr(&a.value, ctes, ctx);
}

fn collect_from_query(query: &Query, parent_ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    let mut local_ctes = parent_ctes.clone();
    if let Some(With { cte_tables, .. }) = &query.with {
        for cte in cte_tables {
            local_ctes.insert(cte.alias.name.value.to_ascii_lowercase());
            collect_from_query(&cte.query, &local_ctes, ctx);
        }
    }
    collect_from_set_expr(&query.body, &local_ctes, ctx);
    for ob in &query.order_by {
        collect_from_order_by(ob, &local_ctes, ctx);
    }
    if let Some(lim) = &query.limit {
        collect_from_expr(lim, &local_ctes, ctx);
    }
    for lb in &query.limit_by {
        collect_from_expr(lb, &local_ctes, ctx);
    }
    if let Some(off) = &query.offset {
        collect_from_expr(&off.value, &local_ctes, ctx);
    }
}

fn collect_from_set_expr(expr: &SetExpr, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    match expr {
        SetExpr::Select(select) => collect_from_select(select, ctes, ctx),
        SetExpr::SetOperation { left, right, .. } => {
            collect_from_set_expr(left, ctes, ctx);
            collect_from_set_expr(right, ctes, ctx);
        }
        SetExpr::Query(sub) => {
            collect_from_query(sub, ctes, ctx);
        }
        SetExpr::Values(Values { rows, .. }) => {
            for row in rows {
                for e in row {
                    collect_from_expr(e, ctes, ctx);
                }
            }
        }
        SetExpr::Insert(stmt) | SetExpr::Update(stmt) => {
            collect_from_statement(stmt, ctes, ctx);
        }
        SetExpr::Table(t) => {
            if t.schema_name.is_some() {
                if ctx.schema_violation.is_none() {
                    ctx.schema_violation = Some("Cross-schema TABLE command is prohibited.".into());
                }
            } else if let Some(name) = &t.table_name {
                let lower = name.to_ascii_lowercase();
                if !ctes.contains(&lower) {
                    ctx.referenced_tables.insert(name.clone());
                }
            }
        }
    }
}

fn collect_from_select(select: &Select, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    if let Some(top) = &select.top {
        if let Some(sqlparser::ast::TopQuantity::Expr(e)) = &top.quantity {
            collect_from_expr(e, ctes, ctx);
        }
    }
    for item in &select.projection {
        collect_from_select_item(item, ctes, ctx);
    }
    for twj in &select.from {
        collect_from_table_with_joins(twj, ctes, ctx);
    }
    for lv in &select.lateral_views {
        collect_from_expr(&lv.lateral_view, ctes, ctx);
    }
    if let Some(sel) = &select.selection {
        collect_from_expr(sel, ctes, ctx);
    }
    if let GroupByExpr::Expressions(exprs) = &select.group_by {
        for e in exprs {
            collect_from_expr(e, ctes, ctx);
        }
    }
    for e in &select.cluster_by {
        collect_from_expr(e, ctes, ctx);
    }
    for e in &select.distribute_by {
        collect_from_expr(e, ctes, ctx);
    }
    for e in &select.sort_by {
        collect_from_expr(e, ctes, ctx);
    }
    if let Some(hav) = &select.having {
        collect_from_expr(hav, ctes, ctx);
    }
    if let Some(qual) = &select.qualify {
        collect_from_expr(qual, ctes, ctx);
    }
    for nw in &select.named_window {
        collect_from_window_spec(&nw.1, ctes, ctx);
    }
}

fn collect_from_select_item(
    item: &SelectItem,
    ctes: &HashSet<String>,
    ctx: &mut AstCollectContext,
) {
    match item {
        SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
            collect_from_expr(expr, ctes, ctx);
        }
        SelectItem::QualifiedWildcard(prefix, _) => {
            if prefix.0.len() > 1 && ctx.schema_violation.is_none() {
                ctx.schema_violation = Some(format!(
                    "Qualified wildcard '{prefix}.*' referencing cross-schema table is prohibited."
                ));
            }
        }
        SelectItem::Wildcard(_) => {}
    }
}

fn collect_from_table_with_joins(
    twj: &TableWithJoins,
    ctes: &HashSet<String>,
    ctx: &mut AstCollectContext,
) {
    collect_from_table_factor(&twj.relation, ctes, ctx);
    for join in &twj.joins {
        collect_from_table_factor(&join.relation, ctes, ctx);
        match &join.join_operator {
            JoinOperator::Inner(c)
            | JoinOperator::LeftOuter(c)
            | JoinOperator::RightOuter(c)
            | JoinOperator::FullOuter(c)
            | JoinOperator::LeftSemi(c)
            | JoinOperator::RightSemi(c)
            | JoinOperator::LeftAnti(c)
            | JoinOperator::RightAnti(c) => {
                if let JoinConstraint::On(expr) = c {
                    collect_from_expr(expr, ctes, ctx);
                }
            }
            JoinOperator::CrossJoin | JoinOperator::CrossApply | JoinOperator::OuterApply => {}
        }
    }
}

fn collect_from_table_factor(
    tf: &TableFactor,
    ctes: &HashSet<String>,
    ctx: &mut AstCollectContext,
) {
    match tf {
        TableFactor::Table {
            name,
            args,
            with_hints,
            version,
            ..
        } => {
            if let Some(fn_args) = args {
                record_function_name(name, ctx);
                if name.0.len() > 1 && ctx.schema_violation.is_none() {
                    ctx.schema_violation = Some(format!(
                        "Qualified table-valued function '{name}' is prohibited."
                    ));
                }
                for a in fn_args {
                    collect_from_function_arg(a, ctes, ctx);
                }
            } else {
                record_table_name(name, ctes, ctx);
            }
            for hint in with_hints {
                collect_from_expr(hint, ctes, ctx);
            }
            if let Some(sqlparser::ast::TableVersion::ForSystemTimeAsOf(e)) = version {
                collect_from_expr(e, ctes, ctx);
            }
        }
        TableFactor::Derived { subquery, .. } => {
            collect_from_query(subquery, ctes, ctx);
        }
        TableFactor::Function { name, args, .. } => {
            record_function_name(name, ctx);
            for a in args {
                collect_from_function_arg(a, ctes, ctx);
            }
        }
        TableFactor::TableFunction { expr, .. } => {
            collect_from_expr(expr, ctes, ctx);
        }
        TableFactor::UNNEST { array_exprs, .. } => {
            for expr in array_exprs {
                collect_from_expr(expr, ctes, ctx);
            }
        }
        TableFactor::JsonTable { json_expr, .. } => {
            collect_from_expr(json_expr, ctes, ctx);
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            collect_from_table_with_joins(table_with_joins, ctes, ctx);
        }
        TableFactor::Pivot {
            table,
            aggregate_function,
            ..
        } => {
            collect_from_table_factor(table, ctes, ctx);
            collect_from_expr(aggregate_function, ctes, ctx);
        }
        TableFactor::Unpivot { table, .. } => {
            collect_from_table_factor(table, ctes, ctx);
        }
    }
}

fn collect_from_function(func: &Function, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    record_function_name(&func.name, ctx);
    for arg in &func.args {
        collect_from_function_arg(arg, ctes, ctx);
    }
    if let Some(filter) = &func.filter {
        collect_from_expr(filter, ctes, ctx);
    }
    if let Some(WindowType::WindowSpec(spec)) = &func.over {
        collect_from_window_spec(spec, ctes, ctx);
    }
    for ob in &func.order_by {
        collect_from_order_by(ob, ctes, ctx);
    }
}

fn collect_from_function_arg(
    arg: &FunctionArg,
    ctes: &HashSet<String>,
    ctx: &mut AstCollectContext,
) {
    let arg_expr = match arg {
        FunctionArg::Named { arg, .. } | FunctionArg::Unnamed(arg) => arg,
    };
    if let FunctionArgExpr::Expr(expr) = arg_expr {
        collect_from_expr(expr, ctes, ctx);
    }
}

fn collect_from_window_spec(
    spec: &sqlparser::ast::WindowSpec,
    ctes: &HashSet<String>,
    ctx: &mut AstCollectContext,
) {
    for expr in &spec.partition_by {
        collect_from_expr(expr, ctes, ctx);
    }
    for ob in &spec.order_by {
        collect_from_order_by(ob, ctes, ctx);
    }
}

fn collect_from_order_by(ob: &OrderByExpr, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    collect_from_expr(&ob.expr, ctes, ctx);
}

fn collect_from_expr(expr: &Expr, ctes: &HashSet<String>, ctx: &mut AstCollectContext) {
    match expr {
        Expr::Subquery(subquery)
        | Expr::Exists { subquery, .. }
        | Expr::ArraySubquery(subquery) => {
            collect_from_query(subquery, ctes, ctx);
        }
        Expr::InSubquery {
            expr: inner,
            subquery,
            ..
        } => {
            collect_from_expr(inner, ctes, ctx);
            collect_from_query(subquery, ctes, ctx);
        }
        Expr::Function(func) => {
            collect_from_function(func, ctes, ctx);
        }
        Expr::AggregateExpressionWithFilter { expr, filter } => {
            collect_from_expr(expr, ctes, ctx);
            collect_from_expr(filter, ctes, ctx);
        }
        Expr::BinaryOp { left, right, .. }
        | Expr::JsonAccess { left, right, .. }
        | Expr::AnyOp { left, right, .. }
        | Expr::AllOp { left, right, .. } => {
            collect_from_expr(left, ctes, ctx);
            collect_from_expr(right, ctes, ctx);
        }
        Expr::IsDistinctFrom(l, r) | Expr::IsNotDistinctFrom(l, r) => {
            collect_from_expr(l, ctes, ctx);
            collect_from_expr(r, ctes, ctx);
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
            collect_from_expr(inner, ctes, ctx);
        }
        Expr::AtTimeZone { timestamp, .. } => {
            collect_from_expr(timestamp, ctes, ctx);
        }
        Expr::Position { expr, r#in } => {
            collect_from_expr(expr, ctes, ctx);
            collect_from_expr(r#in, ctes, ctx);
        }
        Expr::Substring {
            expr,
            substring_from,
            substring_for,
            ..
        } => {
            collect_from_expr(expr, ctes, ctx);
            if let Some(f) = substring_from {
                collect_from_expr(f, ctes, ctx);
            }
            if let Some(l) = substring_for {
                collect_from_expr(l, ctes, ctx);
            }
        }
        Expr::Trim {
            expr,
            trim_what,
            trim_characters,
            ..
        } => {
            collect_from_expr(expr, ctes, ctx);
            if let Some(w) = trim_what {
                collect_from_expr(w, ctes, ctx);
            }
            if let Some(chars) = trim_characters {
                for c in chars {
                    collect_from_expr(c, ctes, ctx);
                }
            }
        }
        Expr::Overlay {
            expr,
            overlay_what,
            overlay_from,
            overlay_for,
        } => {
            collect_from_expr(expr, ctes, ctx);
            collect_from_expr(overlay_what, ctes, ctx);
            collect_from_expr(overlay_from, ctes, ctx);
            if let Some(f) = overlay_for {
                collect_from_expr(f, ctes, ctx);
            }
        }
        Expr::Between {
            expr, low, high, ..
        } => {
            collect_from_expr(expr, ctes, ctx);
            collect_from_expr(low, ctes, ctx);
            collect_from_expr(high, ctes, ctx);
        }
        Expr::InList { expr, list, .. } => {
            collect_from_expr(expr, ctes, ctx);
            for item in list {
                collect_from_expr(item, ctes, ctx);
            }
        }
        Expr::InUnnest {
            expr, array_expr, ..
        } => {
            collect_from_expr(expr, ctes, ctx);
            collect_from_expr(array_expr, ctes, ctx);
        }
        Expr::Like { expr, pattern, .. }
        | Expr::ILike { expr, pattern, .. }
        | Expr::SimilarTo { expr, pattern, .. }
        | Expr::RLike { expr, pattern, .. } => {
            collect_from_expr(expr, ctes, ctx);
            collect_from_expr(pattern, ctes, ctx);
        }
        Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            if let Some(op) = operand {
                collect_from_expr(op, ctes, ctx);
            }
            for c in conditions {
                collect_from_expr(c, ctes, ctx);
            }
            for r in results {
                collect_from_expr(r, ctes, ctx);
            }
            if let Some(el) = else_result {
                collect_from_expr(el, ctes, ctx);
            }
        }
        Expr::ListAgg(la) => {
            collect_from_expr(&la.expr, ctes, ctx);
            if let Some(sep) = &la.separator {
                collect_from_expr(sep, ctes, ctx);
            }
            for ob in &la.within_group {
                collect_from_order_by(ob, ctes, ctx);
            }
        }
        Expr::ArrayAgg(aa) => {
            collect_from_expr(&aa.expr, ctes, ctx);
            if let Some(obs) = &aa.order_by {
                for ob in obs {
                    collect_from_order_by(ob, ctes, ctx);
                }
            }
            if let Some(lim) = &aa.limit {
                collect_from_expr(lim, ctes, ctx);
            }
        }
        Expr::Tuple(exprs) | Expr::Struct { values: exprs, .. } => {
            for e in exprs {
                collect_from_expr(e, ctes, ctx);
            }
        }
        Expr::GroupingSets(sets) | Expr::Cube(sets) | Expr::Rollup(sets) => {
            for group in sets {
                for e in group {
                    collect_from_expr(e, ctes, ctx);
                }
            }
        }
        Expr::Array(arr) => {
            for e in &arr.elem {
                collect_from_expr(e, ctes, ctx);
            }
        }
        Expr::ArrayIndex { obj, indexes } => {
            collect_from_expr(obj, ctes, ctx);
            for idx in indexes {
                collect_from_expr(idx, ctes, ctx);
            }
        }
        Expr::MapAccess { column, keys } => {
            collect_from_expr(column, ctes, ctx);
            for k in keys {
                collect_from_expr(k, ctes, ctx);
            }
        }
        Expr::Interval(iv) => {
            collect_from_expr(&iv.value, ctes, ctx);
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

/// Computes a structural AST fingerprint based on normalized statement tokens.
pub fn compute_ast_fingerprint_from_stmt(stmt: &Statement) -> u64 {
    let raw = stmt.to_string();
    normalize_and_hash_tokens(&raw)
}

/// Computes a 64-bit structural AST fingerprint for anti-plagiarism detection.
#[must_use]
pub fn compute_ast_fingerprint(sql: &str, dialect: Dialect) -> u64 {
    let sanitized = crate::pre_lexer::sanitize_sql(sql);
    let parser_dialect = get_parser_dialect(dialect);
    match sqlparser::parser::Parser::parse_sql(&*parser_dialect, &sanitized) {
        Ok(stmts) => {
            if let Some(first) = stmts.first() {
                compute_ast_fingerprint_from_stmt(first)
            } else {
                normalize_and_hash_tokens(&sanitized)
            }
        }
        Err(_) => normalize_and_hash_tokens(&sanitized),
    }
}

fn normalize_and_hash_tokens(raw: &str) -> u64 {
    let mut normalized = String::with_capacity(raw.len());
    let mut in_string = false;
    let mut prev_was_space = false;

    for ch in raw.chars() {
        if ch == '\'' {
            in_string = !in_string;
            if !in_string {
                normalized.push('?');
            }
            continue;
        }
        if in_string {
            continue;
        }
        if ch.is_whitespace() {
            if !prev_was_space {
                normalized.push(' ');
                prev_was_space = true;
            }
        } else {
            normalized.push(ch.to_ascii_uppercase());
            prev_was_space = false;
        }
    }

    xxhash_rust::xxh3::xxh3_64(normalized.as_bytes())
}

fn query_has_select_into(query: &Query) -> bool {
    query.with.as_ref().is_some_and(|with| {
        with.cte_tables
            .iter()
            .any(|cte| query_has_select_into(&cte.query))
    }) || set_expr_has_select_into(&query.body)
}

fn set_expr_has_select_into(expr: &SetExpr) -> bool {
    match expr {
        SetExpr::Select(select) => select.into.is_some(),
        SetExpr::Query(query) => query_has_select_into(query),
        SetExpr::SetOperation { left, right, .. } => {
            set_expr_has_select_into(left) || set_expr_has_select_into(right)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fulgor_core::Dialect;

    #[test]
    fn mssql_query_only_rejects_select_into() {
        let problem = ProblemSpec {
            allowed_tables: vec!["Employees".to_string()],
            ..Default::default()
        };
        let result = crate::verify_and_rewrite(
            "SELECT * INTO NewEmployees FROM Employees",
            &problem,
            Dialect::Mssql,
            "sandbox",
        );

        assert!(matches!(
            result,
            Err(FulgorError::SecurityViolation(message))
                if message == "SELECT INTO is prohibited in sandbox queries."
        ));
    }
}
