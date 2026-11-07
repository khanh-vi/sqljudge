//! AST Table and Namespace Rewriting engine.

use fulgor_core::{Dialect, FulgorError, ProblemMode, ProblemSpec};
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

    // 5. AST table renaming / namespace injection
    rewrite_statement_tables(stmt, problem.mode, dialect, schema_namespace);

    let rewritten_sql = stmt.to_string();
    Ok((VerifiedSql::new(rewritten_sql), analysis))
}

fn rewrite_statement_tables(
    stmt: &mut Statement,
    mode: ProblemMode,
    dialect: Dialect,
    schema_namespace: &str,
) {
    match stmt {
        Statement::Query(query) => rewrite_query_tables(query, mode, dialect, schema_namespace),
        Statement::Insert { table_name, .. } => {
            rewrite_object_name(table_name, mode, dialect, schema_namespace);
        }
        Statement::Update { table, .. } => {
            rewrite_table_factor(&mut table.relation, mode, dialect, schema_namespace);
        }
        Statement::Delete { from, .. } => {
            let from_tables = match from {
                FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => tables,
            };
            for t in from_tables {
                rewrite_table_factor(&mut t.relation, mode, dialect, schema_namespace);
            }
        }
        _ => {}
    }
}

fn rewrite_query_tables(
    query: &mut Query,
    mode: ProblemMode,
    dialect: Dialect,
    schema_namespace: &str,
) {
    if let Some(sqlparser::ast::With { cte_tables, .. }) = &mut query.with {
        for cte in cte_tables {
            rewrite_query_tables(&mut cte.query, mode, dialect, schema_namespace);
        }
    }
    rewrite_set_expr_tables(&mut query.body, mode, dialect, schema_namespace);
}

fn rewrite_set_expr_tables(
    expr: &mut sqlparser::ast::SetExpr,
    mode: ProblemMode,
    dialect: Dialect,
    schema_namespace: &str,
) {
    match expr {
        sqlparser::ast::SetExpr::Select(select) => {
            for from in &mut select.from {
                rewrite_table_factor(&mut from.relation, mode, dialect, schema_namespace);
                for join in &mut from.joins {
                    rewrite_table_factor(&mut join.relation, mode, dialect, schema_namespace);
                }
            }
        }
        sqlparser::ast::SetExpr::SetOperation { left, right, .. } => {
            rewrite_set_expr_tables(left, mode, dialect, schema_namespace);
            rewrite_set_expr_tables(right, mode, dialect, schema_namespace);
        }
        sqlparser::ast::SetExpr::Query(sub) => {
            rewrite_query_tables(sub, mode, dialect, schema_namespace);
        }
        _ => {}
    }
}

fn rewrite_table_factor(
    tf: &mut TableFactor,
    mode: ProblemMode,
    dialect: Dialect,
    schema_namespace: &str,
) {
    match tf {
        TableFactor::Table { name, .. } => {
            rewrite_object_name(name, mode, dialect, schema_namespace);
        }
        TableFactor::Derived { subquery, .. } => {
            rewrite_query_tables(subquery, mode, dialect, schema_namespace);
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            rewrite_table_factor(
                &mut table_with_joins.relation,
                mode,
                dialect,
                schema_namespace,
            );
            for join in &mut table_with_joins.joins {
                rewrite_table_factor(&mut join.relation, mode, dialect, schema_namespace);
            }
        }
        _ => {}
    }
}

fn rewrite_object_name(
    name: &mut ObjectName,
    mode: ProblemMode,
    dialect: Dialect,
    schema_namespace: &str,
) {
    if let Some(table_ident) = name.0.pop() {
        let table_str = table_ident.value.clone();
        match mode {
            ProblemMode::QueryOnly => match dialect {
                Dialect::Sqlite => {
                    name.0 = vec![Ident::new(table_str)];
                }
                Dialect::Mssql | Dialect::Postgres | Dialect::Mysql => {
                    name.0 = vec![Ident::new(schema_namespace), Ident::new(table_str)];
                }
            },
            ProblemMode::DmlMutation => {
                match dialect {
                    Dialect::Mssql => {
                        // MSSQL temp table convention: #Table in tempdb
                        name.0 = vec![Ident::new(format!("#{table_str}"))];
                    }
                    Dialect::Mysql => {
                        // MySQL scratch table prefix to avoid temp table reopen error 1137
                        name.0 = vec![
                            Ident::new(schema_namespace),
                            Ident::new(format!("w_{table_str}")),
                        ];
                    }
                    Dialect::Postgres | Dialect::Sqlite => {
                        // Postgres & SQLite temporary table
                        name.0 = vec![Ident::new(format!("temp_{table_str}"))];
                    }
                }
            }
        }
    }
}
