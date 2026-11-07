//! Pre-lexer stage for dialect-specific syntax quirks (e.g. T-SQL GO batch separator).

/// Strips standalone `GO` batch separator lines from SQL text.
///
/// Many students and tools (like SSMS) write `GO` at the end of batches.
/// However, Microsoft SQL Server's TDS wire protocol rejects `GO` with a syntax error.
#[must_use]
pub fn sanitize_sql(raw_sql: &str) -> String {
    let mut sanitized = String::with_capacity(raw_sql.len());
    for line in raw_sql.lines() {
        let trimmed = line.trim();
        // Check if the line is solely the 'GO' command (case-insensitive)
        if trimmed.eq_ignore_ascii_case("GO") {
            continue;
        }
        sanitized.push_str(line);
        sanitized.push('\n');
    }
    sanitized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_go_lines() {
        let sql = "SELECT * FROM Employees\nGO\n";
        assert_eq!(sanitize_sql(sql).trim(), "SELECT * FROM Employees");

        let sql_case = "SELECT 1;\ngo\n   Go   \nSELECT 2;";
        let cleaned = sanitize_sql(sql_case);
        assert!(!cleaned.contains("go"));
        assert!(!cleaned.contains("Go"));
        assert!(cleaned.contains("SELECT 1;"));
        assert!(cleaned.contains("SELECT 2;"));
    }
}
