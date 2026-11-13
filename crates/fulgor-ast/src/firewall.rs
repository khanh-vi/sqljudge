//! Semantic firewall and static security analyzer.

use fulgor_core::{Dialect, FulgorError, ProblemMode, ProblemSpec};
use sqlparser::ast::{FromTable, Query, SetExpr, Statement, TableFactor, With};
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
    "pg_ls_dir",
    "lo_import",
    "lo_export",
    "dblink",
    "load_file",
    "benchmark",
    "sleep",
    "load_extension",
    "randomblob",
];

/// Banned administrative, control-flow and file output keywords.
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

/// Inspects a parsed statement against problem security invariants and pedagodical rules.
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

    // 2. Collect CTE names to exclude them from external table whitelisting
    let cte_names = extract_cte_names(stmt);

    // 3. Extract referenced tables
    let mut referenced_tables = HashSet::new();
    collect_tables_from_statement(stmt, &mut referenced_tables);

    // Remove CTE aliases from referenced tables
    for cte in &cte_names {
        referenced_tables.remove(cte);
    }

    // 4. Anti-hardcoding check: must reference at least one real table
    if referenced_tables.is_empty() {
        return Err(FulgorError::SecurityViolation(
            "Query does not reference any database tables (constant/hardcoded answers are prohibited)."
                .to_string(),
        ));
    }

    // 5. Allowed tables whitelisting
    if !problem.allowed_tables.is_empty() {
        let allowed_lower: HashSet<String> = problem
            .allowed_tables
            .iter()
            .map(|t| t.to_ascii_lowercase())
            .collect();

        for table in &referenced_tables {
            if !allowed_lower.contains(&table.to_ascii_lowercase()) {
                return Err(FulgorError::SecurityViolation(format!(
                    "Access to table '{table}' is prohibited for this problem. Allowed tables: {:?}",
                    problem.allowed_tables
                )));
            }
        }
    }

    // 6. Check banned procedures & administrative keywords
    validate_ast_safety(stmt)?;

    // 7. Check problem-specific forbidden keywords
    if !problem.forbidden_ast_keywords.is_empty() {
        let sql_str = stmt.to_string().to_ascii_uppercase();
        for forbidden in &problem.forbidden_ast_keywords {
            if sql_str.contains(&forbidden.to_ascii_uppercase()) {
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
        referenced_tables,
    })
}

fn extract_cte_names(stmt: &Statement) -> HashSet<String> {
    let mut names = HashSet::new();
    if let Statement::Query(query) = stmt {
        if let Some(With { cte_tables, .. }) = &query.with {
            for cte in cte_tables {
                names.insert(cte.alias.name.value.clone());
            }
        }
    }
    names
}

fn collect_tables_from_statement(stmt: &Statement, tables: &mut HashSet<String>) {
    match stmt {
        Statement::Query(query) => collect_tables_from_query(query, tables),
        Statement::Insert { table_name, .. } => {
            tables.insert(table_name.to_string());
        }
        Statement::Update { table, .. } => {
            collect_tables_from_table_factor(&table.relation, tables);
        }
        Statement::Delete { from, .. } => {
            let from_tables = match from {
                FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => tables,
            };
            for t in from_tables {
                collect_tables_from_table_factor(&t.relation, tables);
            }
        }
        _ => {}
    }
}

fn collect_tables_from_query(query: &Query, tables: &mut HashSet<String>) {
    if let Some(With { cte_tables, .. }) = &query.with {
        for cte in cte_tables {
            collect_tables_from_query(&cte.query, tables);
        }
    }
    collect_tables_from_set_expr(&query.body, tables);
}

fn collect_tables_from_set_expr(expr: &sqlparser::ast::SetExpr, tables: &mut HashSet<String>) {
    match expr {
        sqlparser::ast::SetExpr::Select(select) => {
            for from in &select.from {
                collect_tables_from_table_factor(&from.relation, tables);
                for join in &from.joins {
                    collect_tables_from_table_factor(&join.relation, tables);
                }
            }
        }
        sqlparser::ast::SetExpr::SetOperation { left, right, .. } => {
            collect_tables_from_set_expr(left, tables);
            collect_tables_from_set_expr(right, tables);
        }
        sqlparser::ast::SetExpr::Query(sub) => {
            collect_tables_from_query(sub, tables);
        }
        _ => {}
    }
}

fn collect_tables_from_table_factor(tf: &TableFactor, tables: &mut HashSet<String>) {
    match tf {
        TableFactor::Table { name, .. } => {
            if let Some(ident) = name.0.last() {
                tables.insert(ident.value.clone());
            }
        }
        TableFactor::Derived { subquery, .. } => {
            collect_tables_from_query(subquery, tables);
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            collect_tables_from_table_factor(&table_with_joins.relation, tables);
            for join in &table_with_joins.joins {
                collect_tables_from_table_factor(&join.relation, tables);
            }
        }
        _ => {}
    }
}

fn validate_ast_safety(stmt: &Statement) -> Result<(), FulgorError> {
    let sql_upper = stmt.to_string().to_ascii_uppercase();

    for banned in BANNED_KEYWORDS {
        if sql_upper.contains(banned) {
            return Err(FulgorError::SecurityViolation(format!(
                "Command '{banned}' is strictly prohibited."
            )));
        }
    }

    for proc in BANNED_PROCEDURES {
        if sql_upper.contains(&proc.to_ascii_uppercase()) {
            return Err(FulgorError::SecurityViolation(format!(
                "Execution of procedure or function '{proc}' is prohibited."
            )));
        }
    }

    Ok(())
}

/// Computes a structural AST fingerprint based on normalized statement tokens.
pub fn compute_ast_fingerprint_from_stmt(stmt: &Statement) -> u64 {
    // Serialize AST structure and normalize whitespace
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
    // Token-based normalization:
    // 1. Collapse multiple whitespaces
    // 2. Normalize keywords to uppercase
    // 3. Strip string and numeric literals into placeholder tokens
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
