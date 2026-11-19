//! AST Table and Namespace Rewriting engine.

use fulgor_core::{Dialect, FulgorError, ProblemSpec};
use sqlparser::ast::{FromTable, Ident, ObjectName, Query, Statement, TableFactor};
use sqlparser::parser::Parser;

use crate::firewall::{get_parser_dialect, inspect_statement, AnalysisResult};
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
    let mut statements = Parser::parse_sql(&*parser_dialect, &sanitized)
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

    // 5. AST table renaming / namespace injection with table-case canonicalization
    rewrite_statement_tables(stmt, dialect, schema_namespace, &problem.allowed_tables);

    let rewritten_sql = stmt.to_string();
    Ok((VerifiedSql::new(rewritten_sql), analysis))
}

fn rewrite_statement_tables(
    stmt: &mut Statement,
    dialect: Dialect,
    schema_namespace: &str,
    allowed_tables: &[String],
) {
    match stmt {
        Statement::Query(query) => {
            rewrite_query_tables(query, dialect, schema_namespace, allowed_tables)
        }
        Statement::Insert { table_name, .. } => {
            rewrite_object_name(table_name, dialect, schema_namespace, allowed_tables);
        }
        Statement::Update { table, .. } => {
            rewrite_table_factor(
                &mut table.relation,
                dialect,
                schema_namespace,
                allowed_tables,
            );
        }
        Statement::Delete { from, .. } => {
            let from_tables = match from {
                FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => tables,
            };
            for t in from_tables {
                rewrite_table_factor(&mut t.relation, dialect, schema_namespace, allowed_tables);
            }
        }
        _ => {}
    }
}

fn rewrite_query_tables(
    query: &mut Query,
    dialect: Dialect,
    schema_namespace: &str,
    allowed_tables: &[String],
) {
    if let Some(sqlparser::ast::With { cte_tables, .. }) = &mut query.with {
        for cte in cte_tables {
            rewrite_query_tables(&mut cte.query, dialect, schema_namespace, allowed_tables);
        }
    }
    rewrite_set_expr_tables(&mut query.body, dialect, schema_namespace, allowed_tables);
}

fn rewrite_set_expr_tables(
    expr: &mut sqlparser::ast::SetExpr,
    dialect: Dialect,
    schema_namespace: &str,
    allowed_tables: &[String],
) {
    match expr {
        sqlparser::ast::SetExpr::Select(select) => {
            for from in &mut select.from {
                rewrite_table_factor(
                    &mut from.relation,
                    dialect,
                    schema_namespace,
                    allowed_tables,
                );
                for join in &mut from.joins {
                    rewrite_table_factor(
                        &mut join.relation,
                        dialect,
                        schema_namespace,
                        allowed_tables,
                    );
                }
            }
        }
        sqlparser::ast::SetExpr::SetOperation { left, right, .. } => {
            rewrite_set_expr_tables(left, dialect, schema_namespace, allowed_tables);
            rewrite_set_expr_tables(right, dialect, schema_namespace, allowed_tables);
        }
        sqlparser::ast::SetExpr::Query(sub) => {
            rewrite_query_tables(sub, dialect, schema_namespace, allowed_tables);
        }
        _ => {}
    }
}

fn rewrite_table_factor(
    tf: &mut TableFactor,
    dialect: Dialect,
    schema_namespace: &str,
    allowed_tables: &[String],
) {
    match tf {
        TableFactor::Table { name, .. } => {
            rewrite_object_name(name, dialect, schema_namespace, allowed_tables);
        }
        TableFactor::Derived { subquery, .. } => {
            rewrite_query_tables(subquery, dialect, schema_namespace, allowed_tables);
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            rewrite_table_factor(
                &mut table_with_joins.relation,
                dialect,
                schema_namespace,
                allowed_tables,
            );
            for join in &mut table_with_joins.joins {
                rewrite_table_factor(
                    &mut join.relation,
                    dialect,
                    schema_namespace,
                    allowed_tables,
                );
            }
        }
        _ => {}
    }
}

fn rewrite_object_name(
    name: &mut ObjectName,
    dialect: Dialect,
    schema_namespace: &str,
    allowed_tables: &[String],
) {
    if let Some(table_ident) = name.0.pop() {
        let table_str = table_ident.value;
        let canonical_table = allowed_tables
            .iter()
            .find(|t| t.eq_ignore_ascii_case(&table_str))
            .cloned()
            .unwrap_or(table_str);

        match dialect {
            Dialect::Sqlite => {
                name.0 = vec![Ident::new(canonical_table)];
            }
            Dialect::Mssql | Dialect::Postgres | Dialect::Mysql => {
                name.0 = vec![Ident::new(schema_namespace), Ident::new(canonical_table)];
            }
        }
    }
}
