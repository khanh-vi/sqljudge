//! Loads the T-SQL problem bank from `problem-bank/` and installs it into the server.
//!
//! Folder format: `docs/dinh-dang-de.md`. Environment scripts are written exactly as students run
//! them in SSMS (no schema names). While loading, every reference to one of the environment's
//! tables is prefixed with `[{namespace}].`, so the SQL Server judge can build each dataset inside
//! the throwaway schema of a single judging run.
//!
//! Dataset `i` of an environment is `schema.sql` → `data.sql` → `hidden/<i>.sql` → `constraints.sql`.
//! The public dataset has no patch. Expected outputs are not stored: the judge runs `solution.sql`
//! on every dataset and caches the result.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use fulgor_core::{Dialect, ProblemMode, ProblemSpec};
use serde::Deserialize;
use serde_json::{json, Value as JsonValue};

use crate::models::{EnvironmentRecord, ProblemDatasetRecord, ProblemRecord, TagDto};
use crate::state::{write_lock, AppState};

/// The bank only holds T-SQL problems.
pub const BANK_DIALECT: Dialect = Dialect::Mssql;
/// `schema_namespace` prefix of datasets created from the bank, so stale ones can be pruned
/// without touching the demo seed data.
pub const BANK_NAMESPACE_PREFIX: &str = "bank_";
const NAMESPACE_QUALIFIER: &str = "[{namespace}].";
/// Rows per table shown on the workspace "sample data" tab. That tab promises the dry run uses
/// exactly this data, so the whole public dataset is shown (class datasets are a few dozen rows).
const SAMPLE_ROW_LIMIT: usize = 200;
const DEFAULT_TIME_LIMIT_MS: u32 = 2000;
const DEFAULT_FLOAT_EPSILON: f64 = 1e-6;

// ---------------------------------------------------------------------------
// Loaded bank
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ProblemBank {
    pub environments: Vec<BankEnvironment>,
    pub problems: Vec<BankProblem>,
}

#[derive(Debug, Clone)]
pub struct BankEnvironment {
    pub slug: String,
    pub name: String,
    pub description_md: String,
    /// Table names in `schema.sql` order.
    pub tables: Vec<String>,
    /// Same shape as the frontend `SchemaMetadata` type.
    pub schema_metadata: JsonValue,
    /// Public dataset first, then one per file in `hidden/`.
    pub datasets: Vec<BankDataset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankDataset {
    pub name: String,
    pub schema_namespace: String,
    pub is_public: bool,
    pub weight_score: i32,
    pub ddl_script: String,
    pub seed_script: String,
}

#[derive(Debug, Clone)]
pub struct BankProblem {
    pub code: String,
    pub slug: String,
    pub title: String,
    pub environment: String,
    pub difficulty: String,
    pub mode: ProblemMode,
    pub tags: Vec<String>,
    pub statement_md: String,
    pub solution_sql: String,
    pub check_query: Option<String>,
    pub strict_order: bool,
    pub float_epsilon: f64,
    pub time_limit_ms: i32,
    pub forbidden: Vec<String>,
}

impl BankProblem {
    #[must_use]
    pub fn solution_queries(&self) -> HashMap<String, String> {
        HashMap::from([(BANK_DIALECT.as_str().to_string(), self.solution_sql.clone())])
    }

    #[must_use]
    pub fn verification_queries(&self) -> Option<HashMap<String, String>> {
        self.check_query
            .as_ref()
            .map(|q| HashMap::from([(BANK_DIALECT.as_str().to_string(), q.clone())]))
    }

    /// Value of the Postgres `problem_mode` enum.
    #[must_use]
    pub const fn mode_db_value(&self) -> &'static str {
        match self.mode {
            ProblemMode::QueryOnly => "query_only",
            ProblemMode::DmlMutation => "dml_mutation",
        }
    }
}

// ---------------------------------------------------------------------------
// TOML files
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvironmentToml {
    slug: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    #[allow(dead_code)]
    source: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProblemToml {
    code: String,
    title: String,
    environment: String,
    difficulty: String,
    mode: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    #[allow(dead_code)]
    source: Option<String>,
    #[serde(default)]
    judge: JudgeToml,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct JudgeToml {
    order: Option<String>,
    column_names: Option<String>,
    float_epsilon: Option<f64>,
    time_limit_ms: Option<u32>,
    check_query: Option<String>,
    #[serde(default)]
    forbidden: Vec<String>,
}

// ---------------------------------------------------------------------------
// Loading
// ---------------------------------------------------------------------------

/// Folder to load: `PROBLEM_BANK_DIR` if set (it must exist), otherwise `./problem-bank` when present.
pub fn resolve_dir() -> Result<Option<PathBuf>, String> {
    match std::env::var("PROBLEM_BANK_DIR") {
        Ok(value) if !value.trim().is_empty() => {
            let path = PathBuf::from(value.trim());
            if path.is_dir() {
                Ok(Some(path))
            } else {
                Err(format!(
                    "PROBLEM_BANK_DIR={} is not a directory",
                    path.display()
                ))
            }
        }
        _ => {
            let path = PathBuf::from("problem-bank");
            Ok(path.is_dir().then_some(path))
        }
    }
}

/// Reads and validates the whole bank. Any malformed file fails the load, so a broken bank
/// stops the deploy instead of silently publishing half of it.
pub fn load(dir: &Path) -> Result<ProblemBank, String> {
    let mut environments = Vec::new();
    for path in sorted_subdirs(&dir.join("environments"))? {
        environments.push(load_environment(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    }

    let mut problems = Vec::new();
    for path in sorted_subdirs(&dir.join("problems"))? {
        problems.push(
            load_problem(&path, &environments).map_err(|e| format!("{}: {e}", path.display()))?,
        );
    }

    let mut codes = HashSet::new();
    for problem in &problems {
        if !codes.insert(problem.code.to_ascii_uppercase()) {
            return Err(format!("Duplicate problem code '{}'", problem.code));
        }
    }

    Ok(ProblemBank {
        environments,
        problems,
    })
}

fn sorted_subdirs(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("Cannot read {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    Ok(dirs)
}

fn read_file(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map(|text| text.trim_start_matches('\u{feff}').to_string())
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))
}

fn read_optional(path: &Path) -> Result<Option<String>, String> {
    if path.is_file() {
        read_file(path).map(Some)
    } else {
        Ok(None)
    }
}

fn dir_name(path: &Path) -> Result<String, String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .ok_or_else(|| "Folder name is not valid UTF-8".to_string())
}

/// Input payload for compiling a custom or disk-loaded SQL environment into datasets and schema metadata.
#[derive(Debug, Clone)]
pub struct EnvironmentCompileInput {
    pub slug: String,
    pub name: String,
    pub description_md: String,
    pub schema_sql: String,
    pub data_sql: String,
    pub constraints_sql: Option<String>,
    pub hidden_patches: Vec<(String, String)>,
}

/// Validates and returns whether a problem or environment slug matches `a-z`, `0-9`, or `-`.
pub fn is_valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 120
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Compiles raw environment DDL/DML scripts and optional hidden patches into a `BankEnvironment`.
pub fn compile_environment(
    input: EnvironmentCompileInput,
    namespace_prefix: &str,
) -> Result<BankEnvironment, String> {
    if !is_valid_slug(&input.slug) || input.slug.len() > 40 {
        return Err(format!(
            "slug '{}' must be a-z, 0-9 or '-' (at most 40 characters)",
            input.slug
        ));
    }
    if input.name.trim().is_empty() {
        return Err("environment name is empty".to_string());
    }

    let tables = parse_create_tables(&input.schema_sql).map_err(|e| format!("schema.sql: {e}"))?;
    if tables.is_empty() {
        return Err("schema.sql has no CREATE TABLE".to_string());
    }
    let table_names: Vec<String> = tables.iter().map(|t| t.name.clone()).collect();
    let table_set: HashSet<String> = table_names.iter().map(|t| t.to_ascii_uppercase()).collect();
    if table_set.len() != table_names.len() {
        return Err("schema.sql declares the same table twice".to_string());
    }
    for table in &tables {
        for column in &table.columns {
            if table_set.contains(&column.name.to_ascii_uppercase()) {
                return Err(format!(
                    "column {}.{} has the same name as a table; the loader could not tell them apart",
                    table.name, column.name
                ));
            }
        }
    }

    let mut foreign_keys = scan_foreign_keys(&input.schema_sql);
    if let Some(ref c) = input.constraints_sql {
        foreign_keys.extend(scan_foreign_keys(c));
    }
    let inserts = scan_inserts(&input.data_sql, &tables);
    let schema_metadata = build_schema_metadata(
        &input.slug,
        input.name.trim(),
        &tables,
        &foreign_keys,
        &inserts,
    );

    let qualify = |script: &str| qualify_tables(script, &table_set);
    let ddl_script = qualify(&input.schema_sql);
    let seed_parts = |patch: Option<&str>| {
        let mut parts = vec![qualify(&input.data_sql)];
        if let Some(p) = patch {
            parts.push(qualify(p));
        }
        if let Some(ref c) = input.constraints_sql {
            parts.push(qualify(c));
        }
        parts.join("\nGO\n")
    };

    let dataset_count = input.hidden_patches.len() + 1;
    let weights = split_weights(dataset_count);
    let namespace_base = format!("{namespace_prefix}{}", input.slug.replace('-', "_"));
    let mut datasets = vec![BankDataset {
        name: "Bộ công khai".to_string(),
        schema_namespace: format!("{namespace_base}_pub"),
        is_public: true,
        weight_score: weights[0],
        ddl_script: ddl_script.clone(),
        seed_script: seed_parts(None),
    }];
    for (index, (stem, patch)) in input.hidden_patches.iter().enumerate() {
        let suffix: String = stem
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let schema_namespace = format!("{namespace_base}_h_{suffix}");
        if schema_namespace.len() > 64 {
            return Err(format!("hidden/{stem}.sql: file name is too long"));
        }
        datasets.push(BankDataset {
            name: format!("Bộ ẩn {}", index + 1),
            schema_namespace,
            is_public: false,
            weight_score: weights[index + 1],
            ddl_script: ddl_script.clone(),
            seed_script: seed_parts(Some(patch)),
        });
    }

    Ok(BankEnvironment {
        slug: input.slug,
        name: input.name.trim().to_string(),
        description_md: input.description_md.trim().to_string(),
        tables: table_names,
        schema_metadata,
        datasets,
    })
}

fn load_environment(path: &Path) -> Result<BankEnvironment, String> {
    let meta: EnvironmentToml = toml::from_str(&read_file(&path.join("environment.toml"))?)
        .map_err(|e| format!("environment.toml: {e}"))?;
    let folder = dir_name(path)?;
    if meta.slug != folder {
        return Err(format!(
            "slug '{}' must match the folder name '{folder}'",
            meta.slug
        ));
    }

    let schema_sql = read_file(&path.join("schema.sql"))?;
    let data_sql = read_file(&path.join("data.sql"))?;
    let constraints_sql = read_optional(&path.join("constraints.sql"))?;

    let mut hidden_patches = Vec::new();
    let hidden_dir = path.join("hidden");
    if hidden_dir.is_dir() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&hidden_dir)
            .map_err(|e| format!("Cannot read {}: {e}", hidden_dir.display()))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("sql"))
            })
            .collect();
        files.sort();
        for file in files {
            let stem = file
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| format!("{}: file name is not valid UTF-8", file.display()))?
                .to_string();
            hidden_patches.push((stem, read_file(&file)?));
        }
    }

    compile_environment(
        EnvironmentCompileInput {
            slug: meta.slug,
            name: meta.name,
            description_md: meta.description,
            schema_sql,
            data_sql,
            constraints_sql,
            hidden_patches,
        },
        BANK_NAMESPACE_PREFIX,
    )
}

/// Splits 100 points evenly; the public dataset takes the remainder.
fn split_weights(count: usize) -> Vec<i32> {
    let count_i32 = i32::try_from(count.max(1)).unwrap_or(i32::MAX);
    let base = 100 / count_i32;
    let mut weights = vec![base; count.max(1)];
    weights[0] += 100 - base * count_i32;
    weights
}

fn load_problem(path: &Path, environments: &[BankEnvironment]) -> Result<BankProblem, String> {
    let meta: ProblemToml = toml::from_str(&read_file(&path.join("problem.toml"))?)
        .map_err(|e| format!("problem.toml: {e}"))?;
    let slug = dir_name(path)?;
    if !is_valid_slug(&slug) {
        return Err(
            "folder name (the slug) must be a-z, 0-9 or '-', at most 120 characters".to_string(),
        );
    }

    let code = meta.code.trim().to_string();
    if code.is_empty() || code.len() > 30 {
        return Err("code must be 1 to 30 characters".to_string());
    }
    let title = meta.title.trim().to_string();
    if title.is_empty() {
        return Err("title is empty".to_string());
    }
    if !environments.iter().any(|env| env.slug == meta.environment) {
        return Err(format!("unknown environment '{}'", meta.environment));
    }
    if !matches!(meta.difficulty.as_str(), "easy" | "medium" | "hard") {
        return Err(format!(
            "difficulty '{}' must be easy, medium or hard",
            meta.difficulty
        ));
    }
    let mode = match meta.mode.as_str() {
        "query" => ProblemMode::QueryOnly,
        "dml" => ProblemMode::DmlMutation,
        other => return Err(format!("mode '{other}' must be query or dml")),
    };

    let judge = meta.judge;
    let strict_order = match judge.order.as_deref().unwrap_or("any") {
        "any" => false,
        "exact" => true,
        other => return Err(format!("judge.order '{other}' must be any or exact")),
    };
    match judge.column_names.as_deref().unwrap_or("ignore") {
        "ignore" => {}
        "match" => {
            return Err(
                "judge.column_names = \"match\" is not supported by the server yet".to_string(),
            )
        }
        other => {
            return Err(format!(
                "judge.column_names '{other}' must be ignore or match"
            ))
        }
    }
    let check_query = judge
        .check_query
        .map(|q| q.trim().to_string())
        .filter(|q| !q.is_empty());
    match (mode, check_query.is_some()) {
        (ProblemMode::DmlMutation, false) => {
            return Err("judge.check_query is required when mode = \"dml\"".to_string())
        }
        (ProblemMode::QueryOnly, true) => {
            return Err("judge.check_query is only allowed when mode = \"dml\"".to_string())
        }
        _ => {}
    }
    let float_epsilon = judge.float_epsilon.unwrap_or(DEFAULT_FLOAT_EPSILON);
    if !float_epsilon.is_finite() || float_epsilon < 0.0 {
        return Err("judge.float_epsilon must be a non-negative number".to_string());
    }
    let time_limit = judge.time_limit_ms.unwrap_or(DEFAULT_TIME_LIMIT_MS);
    if !(100..=30_000).contains(&time_limit) {
        return Err("judge.time_limit_ms must be between 100 and 30000".to_string());
    }
    let time_limit_ms = i32::try_from(time_limit).map_err(|e| e.to_string())?;

    let statement_md = read_file(&path.join("statement.md"))?.trim().to_string();
    if statement_md.is_empty() {
        return Err("statement.md is empty".to_string());
    }
    let solution_sql = read_file(&path.join("solution.sql"))?.trim().to_string();
    if solution_sql.is_empty() {
        return Err("solution.sql is empty".to_string());
    }
    if solution_sql
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case("GO"))
    {
        return Err("solution.sql must be a single statement without GO".to_string());
    }

    let tags = meta
        .tags
        .iter()
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    let forbidden = judge
        .forbidden
        .iter()
        .map(|k| k.trim().to_ascii_uppercase())
        .filter(|k| !k.is_empty())
        .collect();

    let problem = BankProblem {
        code,
        slug,
        title,
        environment: meta.environment,
        difficulty: meta.difficulty,
        mode,
        tags,
        statement_md,
        solution_sql,
        check_query,
        strict_order,
        float_epsilon,
        time_limit_ms,
        forbidden,
    };
    let tables = environments
        .iter()
        .find(|env| env.slug == problem.environment)
        .map(|env| env.tables.clone())
        .unwrap_or_default();
    check_sql_parses(&problem, tables)?;
    Ok(problem)
}

/// Runs the solution and check query through the same parser, firewall and table rewriting the
/// judge uses, so a broken statement fails the load instead of every submission.
pub fn check_sql_parses(problem: &BankProblem, allowed_tables: Vec<String>) -> Result<(), String> {
    let spec = ProblemSpec {
        slug: problem.slug.clone(),
        mode: problem.mode,
        strict_order: problem.strict_order,
        float_epsilon: problem.float_epsilon,
        allowed_tables,
        forbidden_ast_keywords: problem.forbidden.clone(),
        solution_queries: problem.solution_queries(),
        verification_queries: problem.verification_queries(),
        ..ProblemSpec::default()
    };
    fulgor_ast::verify_and_rewrite(&problem.solution_sql, &spec, BANK_DIALECT, "sj_load_check")
        .map_err(|e| format!("solution.sql: {e}"))?;
    if let Some(ref check) = problem.check_query {
        fulgor_ast::rewrite_trusted_query(check, &spec, BANK_DIALECT, "sj_load_check")
            .map_err(|e| format!("judge.check_query: {e}"))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Minimal T-SQL lexer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokKind {
    Word,
    QuotedWord,
    Str,
    Number,
    Punct,
    Trivia,
}

#[derive(Debug, Clone, Copy)]
struct Tok<'a> {
    kind: TokKind,
    text: &'a str,
    start: usize,
}

impl Tok<'_> {
    /// Identifier without `[]`/`""` quoting, uppercased (T-SQL identifiers are case-insensitive).
    fn ident(&self) -> Option<String> {
        match self.kind {
            TokKind::Word => Some(self.text.to_ascii_uppercase()),
            TokKind::QuotedWord if self.text.len() >= 2 => {
                let inner = &self.text[1..self.text.len() - 1];
                Some(
                    inner
                        .replace("]]", "]")
                        .replace("\"\"", "\"")
                        .to_ascii_uppercase(),
                )
            }
            _ => None,
        }
    }

    fn is_punct(&self, c: char) -> bool {
        self.kind == TokKind::Punct && self.text.starts_with(c)
    }

    fn is_keyword(&self, keyword: &str) -> bool {
        self.kind == TokKind::Word && self.text.eq_ignore_ascii_case(keyword)
    }
}

fn is_word_start(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '_' | '@' | '#')
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '@' | '#' | '$')
}

/// Splits a script into tokens, keeping comments and whitespace as `Trivia` so the original
/// text can be rebuilt byte for byte.
fn lex(src: &str) -> Vec<Tok<'_>> {
    let chars: Vec<(usize, char)> = src.char_indices().collect();
    let len = chars.len();
    let at = |j: usize| chars.get(j).map(|&(_, c)| c);
    let byte_at = |j: usize| chars.get(j).map_or(src.len(), |&(b, _)| b);
    let skip_quoted = |mut j: usize, close: char| {
        while j < len {
            if chars[j].1 == close {
                if at(j + 1) == Some(close) {
                    j += 2;
                    continue;
                }
                return j + 1;
            }
            j += 1;
        }
        len
    };

    let mut toks = Vec::new();
    let mut i = 0;
    while i < len {
        let c = chars[i].1;
        let next = at(i + 1);
        let (kind, end) = if c.is_whitespace() {
            let mut j = i + 1;
            while at(j).is_some_and(char::is_whitespace) {
                j += 1;
            }
            (TokKind::Trivia, j)
        } else if c == '-' && next == Some('-') {
            let mut j = i + 2;
            while at(j).is_some_and(|ch| ch != '\n') {
                j += 1;
            }
            (TokKind::Trivia, j)
        } else if c == '/' && next == Some('*') {
            let mut j = i + 2;
            while j < len && !(chars[j].1 == '*' && at(j + 1) == Some('/')) {
                j += 1;
            }
            (TokKind::Trivia, (j + 2).min(len))
        } else if c == '\'' {
            (TokKind::Str, skip_quoted(i + 1, '\''))
        } else if (c == 'N' || c == 'n') && next == Some('\'') {
            (TokKind::Str, skip_quoted(i + 2, '\''))
        } else if c == '[' {
            (TokKind::QuotedWord, skip_quoted(i + 1, ']'))
        } else if c == '"' {
            (TokKind::QuotedWord, skip_quoted(i + 1, '"'))
        } else if c.is_ascii_digit() {
            let mut j = i + 1;
            while at(j).is_some_and(|ch| ch.is_ascii_digit() || ch == '.') {
                j += 1;
            }
            if matches!(at(j), Some('e' | 'E')) {
                let mut k = j + 1;
                if matches!(at(k), Some('+' | '-')) {
                    k += 1;
                }
                if at(k).is_some_and(|ch| ch.is_ascii_digit()) {
                    j = k;
                    while at(j).is_some_and(|ch| ch.is_ascii_digit()) {
                        j += 1;
                    }
                }
            }
            (TokKind::Number, j)
        } else if is_word_start(c) {
            let mut j = i + 1;
            while at(j).is_some_and(is_word_char) {
                j += 1;
            }
            (TokKind::Word, j)
        } else {
            (TokKind::Punct, i + 1)
        };
        let start = byte_at(i);
        toks.push(Tok {
            kind,
            text: &src[start..byte_at(end)],
            start,
        });
        i = end;
    }
    toks
}

fn significant(src: &str) -> Vec<Tok<'_>> {
    lex(src)
        .into_iter()
        .filter(|t| t.kind != TokKind::Trivia)
        .collect()
}

/// Prefixes each unqualified reference to one of `tables` (uppercase names) with
/// `[{namespace}].`. Strings, comments and dotted names (`X.T`, `T.COL`) are left alone.
#[must_use]
pub fn qualify_tables(script: &str, tables: &HashSet<String>) -> String {
    let toks = significant(script);
    let mut out = String::with_capacity(script.len() + 256);
    let mut copied = 0;
    for (pos, tok) in toks.iter().enumerate() {
        let Some(name) = tok.ident() else { continue };
        if !tables.contains(&name) {
            continue;
        }
        let prev = pos.checked_sub(1).and_then(|p| toks.get(p));
        let next = toks.get(pos + 1);
        if prev.is_some_and(|t| t.is_punct('.') || t.is_keyword("AS"))
            || next.is_some_and(|t| t.is_punct('.'))
        {
            continue;
        }
        out.push_str(&script[copied..tok.start]);
        out.push_str(NAMESPACE_QUALIFIER);
        copied = tok.start;
    }
    out.push_str(&script[copied..]);
    out
}

// ---------------------------------------------------------------------------
// Schema metadata (schema tab / ERD in the workspace)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct ColumnDef {
    name: String,
    sql_type: String,
    nullable: bool,
    is_pk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TableDef {
    name: String,
    columns: Vec<ColumnDef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ForeignKey {
    table: String,
    column: String,
    ref_table: String,
    ref_column: String,
}

const COLUMN_OPTION_KEYWORDS: &[&str] = &[
    "NOT",
    "NULL",
    "PRIMARY",
    "CONSTRAINT",
    "DEFAULT",
    "IDENTITY",
    "REFERENCES",
    "CHECK",
    "UNIQUE",
    "COLLATE",
    "FOREIGN",
];

/// Index just past the `)` matching the `(` at `open`.
fn matching_paren(toks: &[Tok<'_>], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, tok) in toks[open..].iter().enumerate() {
        if tok.is_punct('(') {
            depth += 1;
        } else if tok.is_punct(')') {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(open + offset + 1);
            }
        }
    }
    None
}

/// Splits the tokens between a pair of parentheses on top-level commas.
fn split_top_level<'t, 'a>(inner: &'t [Tok<'a>]) -> Vec<&'t [Tok<'a>]> {
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, tok) in inner.iter().enumerate() {
        if tok.is_punct('(') {
            depth += 1;
        } else if tok.is_punct(')') {
            depth = depth.saturating_sub(1);
        } else if tok.is_punct(',') && depth == 0 {
            items.push(&inner[start..i]);
            start = i + 1;
        }
    }
    if start < inner.len() {
        items.push(&inner[start..]);
    }
    items
}

/// Identifiers inside the parenthesised list starting at `open`; returns them and the index after `)`.
fn ident_list(toks: &[Tok<'_>], open: usize) -> Option<(Vec<String>, usize)> {
    if !toks.get(open)?.is_punct('(') {
        return None;
    }
    let end = matching_paren(toks, open)?;
    let names = toks[open + 1..end - 1]
        .iter()
        .filter_map(Tok::ident)
        .collect();
    Some((names, end))
}

fn type_text(toks: &[Tok<'_>]) -> String {
    let mut out = String::new();
    let mut prev_word = false;
    for tok in toks {
        let is_word = matches!(tok.kind, TokKind::Word | TokKind::Number);
        if is_word && prev_word {
            out.push(' ');
        }
        out.push_str(tok.text);
        prev_word = is_word;
    }
    out.to_ascii_uppercase()
}

fn parse_create_tables(schema: &str) -> Result<Vec<TableDef>, String> {
    let toks = significant(schema);
    let mut tables = Vec::new();
    let mut i = 0;
    while i + 1 < toks.len() {
        if !(toks[i].is_keyword("CREATE") && toks[i + 1].is_keyword("TABLE")) {
            i += 1;
            continue;
        }
        let name_tok = toks
            .get(i + 2)
            .ok_or_else(|| "CREATE TABLE without a name".to_string())?;
        let name_raw = name_tok
            .ident()
            .ok_or_else(|| "CREATE TABLE without a name".to_string())?;
        if toks.get(i + 3).is_some_and(|t| t.is_punct('.')) {
            return Err(format!(
                "write CREATE TABLE {name_raw} without a schema name (the judge picks the schema)"
            ));
        }
        let name = name_tok
            .text
            .trim_matches(|c| c == '[' || c == ']' || c == '"')
            .to_string();
        let open = i + 3;
        if !toks.get(open).is_some_and(|t| t.is_punct('(')) {
            return Err(format!("CREATE TABLE {name}: expected '('"));
        }
        let end = matching_paren(&toks, open)
            .ok_or_else(|| format!("CREATE TABLE {name}: missing ')'"))?;

        let mut columns: Vec<ColumnDef> = Vec::new();
        let mut pk_columns: Vec<String> = Vec::new();
        for item in split_top_level(&toks[open + 1..end - 1]) {
            let Some(first) = item.first() else { continue };
            let mut body = item;
            if first.is_keyword("CONSTRAINT") {
                body = item.get(2..).unwrap_or(&[]);
            }
            let Some(head) = body.first() else { continue };
            if head.is_keyword("PRIMARY") {
                if let Some(open_idx) = body.iter().position(|t| t.is_punct('(')) {
                    if let Some((cols, _)) = ident_list(body, open_idx) {
                        pk_columns.extend(cols);
                    }
                }
                continue;
            }
            if head.is_keyword("FOREIGN") || head.is_keyword("UNIQUE") || head.is_keyword("CHECK") {
                continue;
            }

            let column_name = head
                .text
                .trim_matches(|c| c == '[' || c == ']' || c == '"')
                .to_string();
            let mut type_end = 1;
            let mut depth = 0usize;
            while let Some(tok) = body.get(type_end) {
                if depth == 0 && COLUMN_OPTION_KEYWORDS.iter().any(|kw| tok.is_keyword(kw)) {
                    break;
                }
                if tok.is_punct('(') {
                    depth += 1;
                } else if tok.is_punct(')') {
                    depth = depth.saturating_sub(1);
                }
                type_end += 1;
            }
            let options = &body[type_end..];
            let not_null = options
                .windows(2)
                .any(|w| w[0].is_keyword("NOT") && w[1].is_keyword("NULL"));
            let inline_pk = options.iter().any(|t| t.is_keyword("PRIMARY"));
            columns.push(ColumnDef {
                name: column_name,
                sql_type: type_text(&body[1..type_end]),
                nullable: !not_null && !inline_pk,
                is_pk: inline_pk,
            });
        }
        for column in &mut columns {
            if pk_columns.contains(&column.name.to_ascii_uppercase()) {
                column.is_pk = true;
                column.nullable = false;
            }
        }
        tables.push(TableDef { name, columns });
        i = end;
    }
    Ok(tables)
}

/// Index of the first token of the comma-separated item that contains `pos`
/// (nested parentheses such as `char(4)` are skipped).
fn item_start(toks: &[Tok<'_>], pos: usize) -> usize {
    let mut depth = 0usize;
    let mut j = pos;
    while j > 0 {
        let tok = &toks[j - 1];
        if tok.is_punct(')') {
            depth += 1;
        } else if tok.is_punct('(') {
            if depth == 0 {
                return j;
            }
            depth -= 1;
        } else if tok.is_punct(',') && depth == 0 {
            return j;
        }
        j -= 1;
    }
    0
}

/// Finds `FOREIGN KEY (a, b) REFERENCES T (x, y)` and inline `col type REFERENCES T (x)`,
/// attributing them to the table of the closest preceding `CREATE TABLE` / `ALTER TABLE`.
fn scan_foreign_keys(script: &str) -> Vec<ForeignKey> {
    let toks = significant(script);
    let mut keys = Vec::new();
    let mut current_table: Option<String> = None;
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i];
        if (tok.is_keyword("CREATE") || tok.is_keyword("ALTER"))
            && toks.get(i + 1).is_some_and(|t| t.is_keyword("TABLE"))
        {
            current_table = toks.get(i + 2).and_then(Tok::ident);
            i += 3;
            continue;
        }
        if tok.is_keyword("REFERENCES") {
            let Some(table) = current_table.clone() else {
                i += 1;
                continue;
            };
            // Source columns: `FOREIGN KEY (...)` right before, else the column this item starts with.
            let source: Option<Vec<String>> = toks[..i]
                .iter()
                .rposition(|t| t.is_keyword("KEY"))
                .filter(|&k| k > 0 && toks[k - 1].is_keyword("FOREIGN"))
                .and_then(|k| ident_list(&toks, k + 1))
                .filter(|(_, after)| *after == i)
                .map(|(cols, _)| cols)
                .or_else(|| {
                    toks.get(item_start(&toks, i))
                        .and_then(Tok::ident)
                        .map(|c| vec![c])
                });
            let ref_table = toks.get(i + 1).and_then(Tok::ident);
            let target = ref_table.as_ref().and_then(|_| ident_list(&toks, i + 2));
            if let (Some(cols), Some(ref_table), Some((ref_cols, after))) =
                (source, ref_table, target)
            {
                for (column, ref_column) in cols.into_iter().zip(ref_cols) {
                    keys.push(ForeignKey {
                        table: table.clone(),
                        column,
                        ref_table: ref_table.clone(),
                        ref_column,
                    });
                }
                i = after;
                continue;
            }
        }
        i += 1;
    }
    keys
}

#[derive(Debug, Default)]
struct TableRows {
    count: usize,
    sample: Vec<Vec<JsonValue>>,
}

fn literal_value(toks: &[Tok<'_>]) -> JsonValue {
    match toks {
        [t] if t.kind == TokKind::Str => {
            let body = t.text.strip_prefix(['N', 'n']).unwrap_or(t.text);
            let inner = body
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .unwrap_or(body);
            JsonValue::String(inner.replace("''", "'"))
        }
        [t] if t.is_keyword("NULL") => JsonValue::Null,
        [t] if t.kind == TokKind::Number => number_value(t.text),
        [sign, t] if sign.is_punct('-') && t.kind == TokKind::Number => {
            number_value(&format!("-{}", t.text))
        }
        _ => JsonValue::String(type_text(toks)),
    }
}

fn number_value(text: &str) -> JsonValue {
    if let Ok(int) = text.parse::<i64>() {
        return json!(int);
    }
    text.parse::<f64>()
        .ok()
        .and_then(serde_json::Number::from_f64)
        .map_or_else(|| JsonValue::String(text.to_string()), JsonValue::Number)
}

/// Collects `INSERT [INTO] T [(cols)] VALUES (...), (...)` rows of the public data, aligned to
/// the table's column order.
fn scan_inserts(data: &str, tables: &[TableDef]) -> HashMap<String, TableRows> {
    let toks = significant(data);
    let mut rows: HashMap<String, TableRows> = HashMap::new();
    let mut i = 0;
    while i < toks.len() {
        if !toks[i].is_keyword("INSERT") {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        if toks.get(j).is_some_and(|t| t.is_keyword("INTO")) {
            j += 1;
        }
        let Some(table_key) = toks.get(j).and_then(Tok::ident) else {
            i += 1;
            continue;
        };
        let Some(table) = tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(&table_key))
        else {
            i = j + 1;
            continue;
        };
        j += 1;
        let explicit_columns = if toks.get(j).is_some_and(|t| t.is_punct('(')) {
            match ident_list(&toks, j) {
                Some((cols, after)) => {
                    j = after;
                    Some(cols)
                }
                None => break,
            }
        } else {
            None
        };
        if !toks.get(j).is_some_and(|t| t.is_keyword("VALUES")) {
            i = j;
            continue;
        }
        j += 1;
        let entry = rows.entry(table_key).or_default();
        while toks.get(j).is_some_and(|t| t.is_punct('(')) {
            let Some(end) = matching_paren(&toks, j) else {
                break;
            };
            let values: Vec<JsonValue> = split_top_level(&toks[j + 1..end - 1])
                .into_iter()
                .map(literal_value)
                .collect();
            entry.count += 1;
            if entry.sample.len() < SAMPLE_ROW_LIMIT {
                let aligned = match explicit_columns {
                    Some(ref cols) => table
                        .columns
                        .iter()
                        .map(|c| {
                            cols.iter()
                                .position(|n| n.eq_ignore_ascii_case(&c.name))
                                .and_then(|p| values.get(p).cloned())
                                .unwrap_or(JsonValue::Null)
                        })
                        .collect(),
                    None => values,
                };
                entry.sample.push(aligned);
            }
            j = end;
            if toks.get(j).is_some_and(|t| t.is_punct(',')) {
                j += 1;
            } else {
                break;
            }
        }
        i = j;
    }
    rows
}

fn build_schema_metadata(
    slug: &str,
    name: &str,
    tables: &[TableDef],
    foreign_keys: &[ForeignKey],
    rows: &HashMap<String, TableRows>,
) -> JsonValue {
    let table_values: Vec<JsonValue> = tables
        .iter()
        .map(|table| {
            let columns: Vec<JsonValue> = table
                .columns
                .iter()
                .map(|column| {
                    let fk = foreign_keys.iter().find(|fk| {
                        fk.table.eq_ignore_ascii_case(&table.name)
                            && fk.column.eq_ignore_ascii_case(&column.name)
                    });
                    let mut value = json!({
                        "name": column.name,
                        "type": column.sql_type,
                        "nullable": column.nullable,
                        "is_pk": column.is_pk,
                        "is_fk": fk.is_some(),
                    });
                    if let (Some(fk), Some(obj)) = (fk, value.as_object_mut()) {
                        let ref_table = tables
                            .iter()
                            .find(|t| t.name.eq_ignore_ascii_case(&fk.ref_table))
                            .map_or_else(|| fk.ref_table.clone(), |t| t.name.clone());
                        obj.insert(
                            "fk_ref".to_string(),
                            json!({ "table": ref_table, "column": fk.ref_column }),
                        );
                    }
                    value
                })
                .collect();
            let table_rows = rows.get(&table.name.to_ascii_uppercase());
            json!({
                "name": table.name,
                "row_count_estimate": table_rows.map_or(0, |r| r.count),
                "columns": columns,
                "sample_rows": table_rows.map(|r| r.sample.clone()).unwrap_or_default(),
            })
        })
        .collect();
    json!({
        "environment_slug": slug,
        "environment_name": name,
        "tables": table_values,
    })
}

// ---------------------------------------------------------------------------
// Installing
// ---------------------------------------------------------------------------

fn record_bank_slugs(state: &AppState, bank: &ProblemBank) {
    let mut slugs = write_lock(&state.bank_problem_slugs);
    *slugs = bank.problems.iter().map(|p| p.slug.clone()).collect();
}

/// Writes the bank to Postgres when the server has one, otherwise into the in-memory stores.
pub async fn install(state: &AppState, bank: &ProblemBank) -> Result<(), String> {
    record_bank_slugs(state, bank);
    if let Some(ref db) = state.db {
        db.sync_problem_bank(bank).await
    } else {
        install_in_memory(state, bank);
        Ok(())
    }
}

/// In-memory variant used when `DATABASE_URL` is unset (local runs and server tests).
pub fn install_in_memory(state: &AppState, bank: &ProblemBank) {
    record_bank_slugs(state, bank);
    let mut environments = write_lock(&state.environments);
    let mut datasets = write_lock(&state.datasets);
    let mut problems = write_lock(&state.problems);

    let mut next_env_id = environments.values().map(|e| e.id).max().unwrap_or(0) + 1;
    let mut next_dataset_id = datasets.iter().map(|d| d.id).max().unwrap_or(0) + 1;
    let mut next_problem_id = problems.values().map(|p| p.id).max().unwrap_or(0) + 1;

    let mut env_ids: HashMap<String, (i64, Vec<String>)> = HashMap::new();
    for env in &bank.environments {
        let env_id = environments.get(&env.slug).map_or_else(
            || {
                next_env_id += 1;
                next_env_id - 1
            },
            |existing| existing.id,
        );
        environments.insert(
            env.slug.clone(),
            EnvironmentRecord {
                id: env_id,
                slug: env.slug.clone(),
                name: env.name.clone(),
                description_md: Some(env.description_md.clone()),
                allowed_tables: env.tables.clone(),
                schema_metadata: env.schema_metadata.clone(),
                created_by: None,
                schema_sql: None,
                data_sql: None,
                constraints_sql: None,
                hidden_patches: Vec::new(),
            },
        );
        datasets.retain(|d| d.environment_id != env_id);
        for ds in &env.datasets {
            datasets.push(ProblemDatasetRecord {
                id: next_dataset_id,
                environment_id: env_id,
                dialect: BANK_DIALECT,
                dataset_name: ds.name.clone(),
                schema_namespace: ds.schema_namespace.clone(),
                is_public: ds.is_public,
                weight_score: ds.weight_score,
                ddl_script: ds.ddl_script.clone(),
                seed_script: ds.seed_script.clone(),
            });
            next_dataset_id += 1;
        }
        env_ids.insert(env.slug.clone(), (env_id, env.tables.clone()));
    }

    for problem in &bank.problems {
        let Some((env_id, tables)) = env_ids.get(&problem.environment) else {
            continue;
        };
        let id = problems.get(&problem.slug).map_or_else(
            || {
                next_problem_id += 1;
                next_problem_id - 1
            },
            |existing| existing.id,
        );
        let tags = problem
            .tags
            .iter()
            .zip(1..)
            .map(|(slug, tag_id)| TagDto {
                id: tag_id,
                slug: slug.clone(),
                name: slug.clone(),
                color_hex: "#3B82F6".to_string(),
            })
            .collect();
        problems.insert(
            problem.slug.clone(),
            ProblemRecord {
                id,
                code: problem.code.clone(),
                slug: problem.slug.clone(),
                title: problem.title.clone(),
                environment_id: *env_id,
                environment_slug: problem.environment.clone(),
                difficulty: problem.difficulty.clone(),
                mode: problem.mode,
                statement_md: problem.statement_md.clone(),
                hint_md: None,
                editorial_md: None,
                strict_order: problem.strict_order,
                case_sensitive_cols: false,
                trim_trailing_space: true,
                float_epsilon: problem.float_epsilon,
                time_limit_ms: u64::try_from(problem.time_limit_ms).unwrap_or(2000),
                max_rows_limit: 100_000,
                allowed_tables: tables.clone(),
                forbidden_ast_keywords: problem.forbidden.clone(),
                solution_queries: problem.solution_queries(),
                verification_queries: problem.verification_queries(),
                total_points: 100,
                accepted_count: 0,
                submission_count: 0,
                is_visible: true,
                created_by: None,
                tags,
                starter_queries: HashMap::new(),
            },
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn tables(names: &[&str]) -> HashSet<String> {
        names.iter().map(|n| n.to_ascii_uppercase()).collect()
    }

    #[test]
    fn qualifies_table_names_but_not_strings_comments_or_dotted_names() {
        let script = "-- KHOA comment\nINSERT INTO KHOA VALUES ('KHOA', N'Khoa ''KHOA''')\n\
                      UPDATE khoa SET TRGKHOA = 'GV01' FROM [KHOA] JOIN dbo.KHOA d ON KHOA.MAKHOA = d.MAKHOA\n\
                      /* KHOA */ ALTER TABLE KHOA ADD CONSTRAINT FK_KHOA FOREIGN KEY (TRGKHOA) REFERENCES GIAOVIEN (MAGV)";
        let out = qualify_tables(script, &tables(&["KHOA", "GIAOVIEN"]));
        assert_eq!(
            out,
            "-- KHOA comment\nINSERT INTO [{namespace}].KHOA VALUES ('KHOA', N'Khoa ''KHOA''')\n\
             UPDATE [{namespace}].khoa SET TRGKHOA = 'GV01' FROM [{namespace}].[KHOA] JOIN dbo.KHOA d ON KHOA.MAKHOA = d.MAKHOA\n\
             /* KHOA */ ALTER TABLE [{namespace}].KHOA ADD CONSTRAINT FK_KHOA FOREIGN KEY (TRGKHOA) REFERENCES [{namespace}].GIAOVIEN (MAGV)"
        );
    }

    #[test]
    fn qualify_keeps_unicode_text_intact() {
        let script =
            "-- Bộ ẩn: thêm dữ liệu\nINSERT INTO SANPHAM VALUES ('ST11', N'Sổ tay', 30000)";
        let out = qualify_tables(script, &tables(&["SANPHAM"]));
        assert_eq!(
            out,
            "-- Bộ ẩn: thêm dữ liệu\nINSERT INTO [{namespace}].SANPHAM VALUES ('ST11', N'Sổ tay', 30000)"
        );
    }

    #[test]
    fn parses_columns_primary_and_foreign_keys() {
        let schema = "CREATE TABLE HOADON (\n SOHD int NOT NULL,\n NGHD smalldatetime,\n TRIGIA money,\n \
                      GIA numeric(4, 2),\n MAKH char(4) REFERENCES KHACHHANG(MAKH),\n CONSTRAINT PK_HD PRIMARY KEY (SOHD)\n)\nGO";
        let parsed = parse_create_tables(schema).unwrap();
        assert_eq!(parsed.len(), 1);
        let cols = &parsed[0].columns;
        assert_eq!(
            cols[0],
            ColumnDef {
                name: "SOHD".into(),
                sql_type: "INT".into(),
                nullable: false,
                is_pk: true
            }
        );
        assert_eq!(cols[1].sql_type, "SMALLDATETIME");
        assert!(cols[1].nullable);
        assert_eq!(cols[3].sql_type, "NUMERIC(4,2)");

        let mut fks = scan_foreign_keys(schema);
        fks.extend(scan_foreign_keys(
            "ALTER TABLE CTHD ADD CONSTRAINT FK01 FOREIGN KEY (SOHD) REFERENCES HOADON (SOHD)\n\
             ALTER TABLE DK ADD CONSTRAINT FK02 FOREIGN KEY (A, B) REFERENCES MH (X, Y)",
        ));
        let pairs: Vec<(&str, &str, &str, &str)> = fks
            .iter()
            .map(|f| {
                (
                    f.table.as_str(),
                    f.column.as_str(),
                    f.ref_table.as_str(),
                    f.ref_column.as_str(),
                )
            })
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("HOADON", "MAKH", "KHACHHANG", "MAKH"),
                ("CTHD", "SOHD", "HOADON", "SOHD"),
                ("DK", "A", "MH", "X"),
                ("DK", "B", "MH", "Y"),
            ]
        );
    }

    #[test]
    fn rejects_schema_qualified_create_table() {
        let err = parse_create_tables("CREATE TABLE dbo.KHOA (MAKHOA char(4))").unwrap_err();
        assert!(err.contains("without a schema name"), "{err}");
    }

    #[test]
    fn collects_sample_rows_with_and_without_column_lists() {
        let tables = parse_create_tables(
            "CREATE TABLE HOCVIEN (MAHV char(5) NOT NULL, HO varchar(40), DIEMTB numeric(4,2))",
        )
        .unwrap();
        let rows = scan_inserts(
            "INSERT INTO HOCVIEN VALUES ('K1101', N'Nguyen Van', 7.5)\n\
             INSERT INTO HOCVIEN (DIEMTB, MAHV) VALUES (-1, 'K1102'), (NULL, 'K1103')",
            &tables,
        );
        let hv = &rows["HOCVIEN"];
        assert_eq!(hv.count, 3);
        assert_eq!(
            hv.sample[0],
            vec![json!("K1101"), json!("Nguyen Van"), json!(7.5)]
        );
        assert_eq!(
            hv.sample[1],
            vec![json!("K1102"), JsonValue::Null, json!(-1)]
        );
        assert_eq!(
            hv.sample[2],
            vec![json!("K1103"), JsonValue::Null, JsonValue::Null]
        );
    }

    #[test]
    fn splits_weights_to_one_hundred() {
        assert_eq!(split_weights(1), vec![100]);
        assert_eq!(split_weights(3), vec![34, 33, 33]);
        assert_eq!(split_weights(4).iter().sum::<i32>(), 100);
    }

    fn repo_bank() -> ProblemBank {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../problem-bank");
        load(&dir).expect("repository problem bank must load")
    }

    #[test]
    fn repository_bank_loads() {
        let bank = repo_bank();
        let env_slugs: Vec<&str> = bank.environments.iter().map(|e| e.slug.as_str()).collect();
        assert_eq!(env_slugs, vec!["qlbh", "qlgv"]);
        assert!(bank.problems.len() >= 10);

        let qlbh = &bank.environments[0];
        assert_eq!(
            qlbh.tables,
            vec!["KHACHHANG", "NHANVIEN", "SANPHAM", "HOADON", "CTHD"]
        );
        // One public dataset plus one per patch in hidden/, so adding a patch needs no test change.
        let hidden_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../problem-bank/environments/qlbh/hidden");
        let hidden_patches = std::fs::read_dir(hidden_dir)
            .expect("qlbh/hidden must exist")
            .filter(|e| {
                e.as_ref()
                    .is_ok_and(|e| e.path().extension().is_some_and(|x| x == "sql"))
            })
            .count();
        assert!(hidden_patches >= 2);
        assert_eq!(qlbh.datasets.len(), hidden_patches + 1);
        assert!(qlbh.datasets[0].is_public);
        assert_eq!(
            qlbh.datasets.iter().map(|d| d.weight_score).sum::<i32>(),
            100
        );

        let dml = bank.problems.iter().find(|p| p.code == "QLBH-04").unwrap();
        assert_eq!(dml.mode, ProblemMode::DmlMutation);
        assert_eq!(
            dml.check_query.as_deref(),
            Some("SELECT MASP, GIA FROM SANPHAM")
        );
        let ordered = bank.problems.iter().find(|p| p.code == "QLBH-02").unwrap();
        assert!(ordered.strict_order);

        let tables_meta = qlbh.schema_metadata["tables"].as_array().unwrap();
        let hoadon = tables_meta.iter().find(|t| t["name"] == "HOADON").unwrap();
        let makh = hoadon["columns"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "MAKH")
            .unwrap();
        assert_eq!(
            makh["fk_ref"],
            json!({ "table": "KHACHHANG", "column": "MAKH" })
        );
        assert!(hoadon["row_count_estimate"].as_u64().unwrap() > 0);
    }

    #[test]
    fn repository_bank_scripts_have_no_unqualified_table_reference() {
        for env in repo_bank().environments {
            let table_set: HashSet<String> =
                env.tables.iter().map(|t| t.to_ascii_uppercase()).collect();
            for ds in &env.datasets {
                for script in [&ds.ddl_script, &ds.seed_script] {
                    let toks = significant(script);
                    for (pos, tok) in toks.iter().enumerate() {
                        let Some(name) = tok.ident() else { continue };
                        if !table_set.contains(&name)
                            || toks.get(pos + 1).is_some_and(|t| t.is_punct('.'))
                        {
                            continue;
                        }
                        assert!(
                            pos > 0 && toks[pos - 1].is_punct('.'),
                            "{}/{}: unqualified table {name}",
                            env.slug,
                            ds.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rejects_dml_problem_without_check_query() {
        let dir = std::env::temp_dir().join(format!("bank-test-{}", uuid::Uuid::new_v4()));
        let problem_dir = dir.join("p-01");
        std::fs::create_dir_all(&problem_dir).unwrap();
        std::fs::write(
            problem_dir.join("problem.toml"),
            "code = \"P-01\"\ntitle = \"T\"\nenvironment = \"qlbh\"\ndifficulty = \"easy\"\nmode = \"dml\"\n",
        )
        .unwrap();
        std::fs::write(problem_dir.join("statement.md"), "x").unwrap();
        std::fs::write(
            problem_dir.join("solution.sql"),
            "UPDATE SANPHAM SET GIA = 1",
        )
        .unwrap();
        let envs = repo_bank().environments;
        let err = load_problem(&problem_dir, &envs).unwrap_err();
        assert!(err.contains("check_query is required"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
