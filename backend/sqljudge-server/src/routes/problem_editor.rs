//! Teacher problem & testcase editor endpoints (`docs/dinh-dang-de.md`).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{
    ColumnNameMode, DatasetSpec, FulgorError, ProblemMode, ProblemSpec, ReferenceOutput, UserRole,
    Verdict,
};
use fulgor_judge::{execute_sandbox, generate_reference, DatasetScripts, Namespace};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::auth::{AuthUser, SubadminUser};
use crate::db::tag_display_name;
use crate::errors::{api_error, ApiError};
use crate::models::{
    AffectedProblemCheckDto, DatasetSummaryDto, EnvironmentEditorDto, EnvironmentRecord,
    EnvironmentSummaryDto, HiddenPatchDto, ProblemDatasetRecord, ProblemEditorDto, ProblemRecord,
    TagDto, WrongSolutionDto,
};
use crate::problem_bank::{
    check_sql_parses, compile_environment, is_valid_slug, BankEnvironment, BankProblem,
    EnvironmentCompileInput, BANK_DIALECT, BANK_NAMESPACE_PREFIX,
};
use crate::sandbox_gate::SandboxKind;
use crate::state::{read_lock, write_lock, AppState};
use crate::tags::{canonical_slug, catalog_topics};

const CUSTOM_NAMESPACE_PREFIX: &str = "custom_";

#[derive(Debug, Deserialize)]
pub struct HiddenPatchInput {
    pub name: String,
    pub sql: String,
}

#[derive(Debug, Deserialize)]
pub struct SaveEnvironmentRequest {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description_md: String,
    pub schema_sql: String,
    pub data_sql: String,
    #[serde(default)]
    pub constraints_sql: Option<String>,
    #[serde(default)]
    pub hidden_patches: Vec<HiddenPatchInput>,
}

#[derive(Debug, Deserialize)]
pub struct ProblemDraftRequest {
    pub code: String,
    pub slug: String,
    pub title: String,
    pub environment_slug: String,
    pub difficulty: String,
    pub mode: String,
    #[serde(default)]
    pub statement_md: String,
    #[serde(default)]
    pub hint_md: Option<String>,
    #[serde(default)]
    pub editorial_md: Option<String>,
    #[serde(default)]
    pub strict_order: bool,
    #[serde(default = "default_float_epsilon")]
    pub float_epsilon: f64,
    #[serde(default = "default_time_limit_ms")]
    pub time_limit_ms: u32,
    #[serde(default)]
    pub forbidden_ast_keywords: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub solution_sql: String,
    #[serde(default)]
    pub check_query: Option<String>,
    #[serde(default)]
    pub wrong_solutions: Vec<WrongSolutionDto>,
    #[serde(default)]
    pub is_visible: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct VisibilityRequest {
    pub is_visible: bool,
}

#[derive(Debug, Serialize)]
pub struct VisibilityResponse {
    pub slug: String,
    pub is_visible: bool,
}

#[derive(Debug, Serialize)]
pub struct EditableProblemSummaryDto {
    pub id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub environment_slug: String,
    pub is_bank: bool,
    pub is_visible: bool,
    pub created_by: Option<i64>,
    pub difficulty: String,
    pub mode: ProblemMode,
}

const fn default_float_epsilon() -> f64 {
    1e-6
}

const fn default_time_limit_ms() -> u32 {
    2000
}

#[derive(Debug, Serialize)]
pub struct DatasetVerifyResult {
    pub dataset_id: i64,
    pub dataset_name: String,
    pub is_public: bool,
    pub row_count: usize,
    pub columns: Vec<String>,
    pub preview: Vec<Vec<String>>,
    pub execution_time_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct WrongVerifyResult {
    pub name: String,
    pub caught: bool,
    pub verdict: String,
    pub caught_on: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProblemVerifyResponse {
    pub valid: bool,
    pub sandbox_executed: bool,
    pub warnings: Vec<String>,
    pub datasets: Vec<DatasetVerifyResult>,
    pub wrong_results: Vec<WrongVerifyResult>,
}

fn db_err(message: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", message)
}

fn vi_sql_error(raw: &str) -> String {
    raw.replace("Security policy violation:", "Vi phạm chính sách bảo mật:")
        .replace("SQL syntax error:", "Lỗi cú pháp SQL:")
}

fn parse_mode_input(raw: &str) -> Result<ProblemMode, ApiError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "query" | "query_only" => Ok(ProblemMode::QueryOnly),
        "dml" | "dml_mutation" => Ok(ProblemMode::DmlMutation),
        other => Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PROBLEM_MODE",
            format!(
                "Loại bài '{other}' chỉ hỗ trợ 'query_only' ('query') hoặc 'dml_mutation' ('dml')."
            ),
        )),
    }
}

fn parse_difficulty_input(raw: &str) -> Result<String, ApiError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if matches!(normalized.as_str(), "easy" | "medium" | "hard") {
        Ok(normalized)
    } else {
        Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_DIFFICULTY",
            format!("Độ khó '{raw}' chỉ hỗ trợ 'easy', 'medium' hoặc 'hard'."),
        ))
    }
}

struct ValidatedDraft {
    code: String,
    slug: String,
    title: String,
    environment_slug: String,
    difficulty: String,
    mode: ProblemMode,
    statement_md: String,
    hint_md: Option<String>,
    editorial_md: Option<String>,
    strict_order: bool,
    float_epsilon: f64,
    time_limit_ms: i32,
    forbidden: Vec<String>,
    tags: Vec<String>,
    solution_sql: String,
    check_query: Option<String>,
    wrong_solutions: Vec<WrongSolutionDto>,
    is_visible: Option<bool>,
}

fn validate_draft(
    payload: ProblemDraftRequest,
    allowed_tables: Vec<String>,
    require_statement: bool,
) -> Result<ValidatedDraft, ApiError> {
    let code = payload.code.trim().to_string();
    let slug = payload.slug.trim().to_string();
    let title = payload.title.trim().to_string();
    let environment_slug = payload.environment_slug.trim().to_string();
    let statement_md = payload.statement_md.trim().to_string();
    let solution_sql = payload.solution_sql.trim().to_string();

    if code.is_empty() || code.chars().count() > 30 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PROBLEM_CODE",
            "Mã đề phải từ 1 đến 30 ký tự.",
        ));
    }
    if !is_valid_slug(&slug) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PROBLEM_SLUG",
            "Slug chỉ được chứa chữ thường a-z, số 0-9 hoặc dấu '-' (1 đến 120 ký tự).",
        ));
    }
    if title.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PROBLEM_TITLE",
            "Tên đề bài không được để trống.",
        ));
    }
    if require_statement && statement_md.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PROBLEM_STATEMENT",
            "Nội dung đề bài (Markdown) không được để trống.",
        ));
    }
    if solution_sql.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_SOLUTION_SQL",
            "Lời giải mẫu SQL không được để trống.",
        ));
    }

    let difficulty = parse_difficulty_input(&payload.difficulty)?;
    let mode = parse_mode_input(&payload.mode)?;
    let check_query = payload
        .check_query
        .map(|q| q.trim().to_string())
        .filter(|q| !q.is_empty());

    match (mode, check_query.is_some()) {
        (ProblemMode::DmlMutation, false) => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "CHECK_QUERY_REQUIRED",
                "Cần nhập truy vấn kiểm tra (check_query) khi chọn loại bài DML (INSERT/UPDATE/DELETE).",
            ));
        }
        (ProblemMode::QueryOnly, true) => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "CHECK_QUERY_FORBIDDEN",
                "Chỉ bài DML mới được nhập truy vấn kiểm tra (check_query).",
            ));
        }
        _ => {}
    }

    if !payload.float_epsilon.is_finite() || payload.float_epsilon < 0.0 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_FLOAT_EPSILON",
            "Sai số số thực (float_epsilon) phải là số không âm hợp lệ.",
        ));
    }
    if !(100..=30_000).contains(&payload.time_limit_ms) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_TIME_LIMIT",
            "Giới hạn thời gian phải nằm trong khoảng 100 đến 30000 ms.",
        ));
    }
    let time_limit_ms = i32::try_from(payload.time_limit_ms).map_err(|_| {
        api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_TIME_LIMIT",
            "Giới hạn thời gian không hợp lệ.",
        )
    })?;

    let forbidden: Vec<String> = payload
        .forbidden_ast_keywords
        .into_iter()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .collect();
    let mut tags = Vec::new();
    for raw in payload.tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let canon = canonical_slug(trimmed).ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_PROBLEM_TAG",
                format!("Chủ đề '{trimmed}' không nằm trong danh mục chủ đề hợp lệ."),
            )
        })?;
        if !tags.iter().any(|existing| existing == canon) {
            tags.push(canon.to_string());
        }
    }

    let bank_problem = BankProblem {
        code: code.clone(),
        slug: slug.clone(),
        title: title.clone(),
        environment: environment_slug.clone(),
        difficulty: difficulty.clone(),
        mode,
        tags: tags.clone(),
        statement_md: if statement_md.is_empty() {
            "Draft".to_string()
        } else {
            statement_md.clone()
        },
        solution_sql: solution_sql.clone(),
        check_query: check_query.clone(),
        strict_order: payload.strict_order,
        float_epsilon: payload.float_epsilon,
        time_limit_ms,
        forbidden: forbidden.clone(),
    };
    check_sql_parses(&bank_problem, allowed_tables).map_err(|e| {
        api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_SQL_SCRIPT",
            vi_sql_error(&e),
        )
    })?;

    let mut wrong_solutions = Vec::new();
    for (idx, w) in payload.wrong_solutions.into_iter().enumerate() {
        let name = w.name.trim().to_string();
        let sql_code = w.sql_code.trim().to_string();
        if name.is_empty() && sql_code.is_empty() {
            continue;
        }
        if name.is_empty() || sql_code.is_empty() {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_WRONG_SOLUTION",
                format!(
                    "Bài sai mẫu #{} phải có đầy đủ cả tên và SQL (hoặc xoá dòng trống).",
                    idx + 1
                ),
            ));
        }
        wrong_solutions.push(WrongSolutionDto { name, sql_code });
    }

    Ok(ValidatedDraft {
        code,
        slug,
        title,
        environment_slug,
        difficulty,
        mode,
        statement_md,
        hint_md: payload
            .hint_md
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        editorial_md: payload
            .editorial_md
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        strict_order: payload.strict_order,
        float_epsilon: payload.float_epsilon,
        time_limit_ms,
        forbidden,
        tags,
        solution_sql,
        check_query,
        wrong_solutions,
        is_visible: payload.is_visible,
    })
}

async fn load_env_record(
    state: &AppState,
    slug: &str,
) -> Result<Option<EnvironmentRecord>, ApiError> {
    if let Some(ref db) = state.db {
        return db.get_environment_by_slug(slug).await.map_err(db_err);
    }
    let envs = read_lock(&state.environments);
    Ok(envs.get(slug).cloned())
}

/// GET /api/v1/tags — canonical topic catalog for problem filtering and editing.
pub async fn list_tags() -> Json<Vec<TagDto>> {
    Json(catalog_topics())
}

/// GET /api/v1/environments — list available SQL environments and their datasets (requires login).
pub async fn list_environments(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<EnvironmentSummaryDto>>, ApiError> {
    if let Some(ref db) = state.db {
        return db.list_environments().await.map(Json).map_err(db_err);
    }

    let envs = read_lock(&state.environments);
    let datasets = read_lock(&state.datasets);
    let mut out: Vec<EnvironmentSummaryDto> = envs
        .values()
        .map(|env| {
            let mut env_ds: Vec<DatasetSummaryDto> = datasets
                .iter()
                .filter(|d| d.environment_id == env.id && d.dialect == BANK_DIALECT)
                .map(|d| DatasetSummaryDto {
                    id: d.id,
                    dataset_name: d.dataset_name.clone(),
                    is_public: d.is_public,
                    weight_score: d.weight_score,
                })
                .collect();
            if env_ds.is_empty() {
                env_ds = datasets
                    .iter()
                    .filter(|d| d.environment_id == env.id)
                    .map(|d| DatasetSummaryDto {
                        id: d.id,
                        dataset_name: d.dataset_name.clone(),
                        is_public: d.is_public,
                        weight_score: d.weight_score,
                    })
                    .collect();
            }
            let is_bank = datasets.iter().any(|d| {
                d.environment_id == env.id && d.schema_namespace.starts_with(BANK_NAMESPACE_PREFIX)
            });
            let is_custom = datasets.iter().any(|d| {
                d.environment_id == env.id
                    && d.schema_namespace.starts_with(CUSTOM_NAMESPACE_PREFIX)
            });
            let dataset_count = env_ds.len();
            EnvironmentSummaryDto {
                id: env.id,
                slug: env.slug.clone(),
                name: env.name.clone(),
                description_md: env.description_md.clone(),
                allowed_tables: env.allowed_tables.clone(),
                is_bank,
                is_custom,
                created_by: env.created_by,
                dataset_count,
                datasets: env_ds,
                affected_problems: Vec::new(),
            }
        })
        .collect();
    out.sort_by_key(|e| e.id);
    Ok(Json(out))
}

/// GET /api/v1/subadmin/environments/:slug — fetch full custom environment scripts for editing.
pub async fn get_environment_for_editor(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
) -> Result<Json<EnvironmentEditorDto>, ApiError> {
    let dto = if let Some(ref db) = state.db {
        db.get_environment_for_editor(&slug)
            .await
            .map_err(db_err)?
            .ok_or_else(|| {
                api_error(
                    StatusCode::NOT_FOUND,
                    "ENVIRONMENT_NOT_FOUND",
                    format!("Không tìm thấy môi trường '{slug}'."),
                )
            })?
    } else {
        let envs = read_lock(&state.environments);
        let env = envs.get(&slug).ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "ENVIRONMENT_NOT_FOUND",
                format!("Không tìm thấy môi trường '{slug}'."),
            )
        })?;
        let datasets = read_lock(&state.datasets);
        let is_bank = datasets.iter().any(|d| {
            d.environment_id == env.id && d.schema_namespace.starts_with(BANK_NAMESPACE_PREFIX)
        });
        let is_custom = datasets.iter().any(|d| {
            d.environment_id == env.id && d.schema_namespace.starts_with(CUSTOM_NAMESPACE_PREFIX)
        });
        EnvironmentEditorDto {
            id: env.id,
            slug: env.slug.clone(),
            name: env.name.clone(),
            description_md: env.description_md.clone().unwrap_or_default(),
            schema_sql: env.schema_sql.clone().unwrap_or_default(),
            data_sql: env.data_sql.clone().unwrap_or_default(),
            constraints_sql: env.constraints_sql.clone(),
            hidden_patches: env.hidden_patches.clone(),
            is_bank,
            is_custom,
            created_by: env.created_by,
        }
    };

    if dto.is_bank {
        return Err(api_error(
            StatusCode::CONFLICT,
            "BANK_ENVIRONMENT_PROTECTED",
            format!(
                "Môi trường '{}' thuộc problem-bank/, không thể sửa từ giao diện.",
                dto.slug
            ),
        ));
    }
    if !subadmin.0.role.is_admin() && dto.created_by != Some(subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ người tạo môi trường hoặc quản trị viên mới được chỉnh sửa môi trường này.",
        ));
    }

    Ok(Json(dto))
}

#[allow(clippy::too_many_arguments)]
fn save_environment_in_memory(
    state: &AppState,
    compiled: &BankEnvironment,
    schema_sql: &str,
    data_sql: &str,
    constraints_sql: Option<&str>,
    hidden_patches: Vec<HiddenPatchDto>,
    actor_id: i64,
    actor_role: UserRole,
    allow_update: bool,
) -> Result<EnvironmentSummaryDto, ApiError> {
    let mut envs = write_lock(&state.environments);
    let mut datasets = write_lock(&state.datasets);
    let mut problems = write_lock(&state.problems);

    let existing = envs.get(&compiled.slug).cloned();
    if let Some(ref ex) = existing {
        let has_bank = datasets.iter().any(|d| {
            d.environment_id == ex.id && d.schema_namespace.starts_with(BANK_NAMESPACE_PREFIX)
        });
        if has_bank {
            return Err(api_error(
                StatusCode::CONFLICT,
                "BANK_ENVIRONMENT_PROTECTED",
                format!(
                    "Môi trường '{}' thuộc problem-bank/, hãy chọn slug khác.",
                    compiled.slug
                ),
            ));
        }
        if !allow_update {
            return Err(api_error(
                StatusCode::CONFLICT,
                "ENVIRONMENT_SLUG_EXISTS",
                format!(
                    "Slug môi trường '{}' đã tồn tại. Vui lòng chọn slug khác hoặc dùng nút Sửa.",
                    compiled.slug
                ),
            ));
        }
        if !actor_role.is_admin() && ex.created_by != Some(actor_id) {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Chỉ người tạo môi trường hoặc quản trị viên mới được chỉnh sửa môi trường này.",
            ));
        }
    } else if allow_update {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "ENVIRONMENT_NOT_FOUND",
            format!("Không tìm thấy môi trường '{}'.", compiled.slug),
        ));
    }

    let env_id = existing.as_ref().map_or_else(
        || envs.values().map(|e| e.id).max().unwrap_or(0) + 1,
        |e| e.id,
    );
    let created_by = existing
        .as_ref()
        .and_then(|e| e.created_by)
        .or(Some(actor_id));

    envs.insert(
        compiled.slug.clone(),
        EnvironmentRecord {
            id: env_id,
            slug: compiled.slug.clone(),
            name: compiled.name.clone(),
            description_md: Some(compiled.description_md.clone()),
            allowed_tables: compiled.tables.clone(),
            schema_metadata: compiled.schema_metadata.clone(),
            created_by,
            schema_sql: Some(schema_sql.to_string()),
            data_sql: Some(data_sql.to_string()),
            constraints_sql: constraints_sql.map(str::to_string),
            hidden_patches,
        },
    );

    let keep_namespaces: HashSet<&str> = compiled
        .datasets
        .iter()
        .map(|d| d.schema_namespace.as_str())
        .collect();
    datasets.retain(|d| {
        !(d.environment_id == env_id
            && d.dialect == BANK_DIALECT
            && d.schema_namespace.starts_with(CUSTOM_NAMESPACE_PREFIX)
            && !keep_namespaces.contains(d.schema_namespace.as_str()))
    });

    let mut next_new_id = datasets.iter().map(|d| d.id).max().unwrap_or(0) + 1;
    let mut ds_summaries = Vec::with_capacity(compiled.datasets.len());
    for ds in &compiled.datasets {
        let ds_id = if let Some(existing_ds) = datasets.iter_mut().find(|d| {
            d.environment_id == env_id
                && d.dialect == BANK_DIALECT
                && d.schema_namespace == ds.schema_namespace
        }) {
            existing_ds.dataset_name.clone_from(&ds.name);
            existing_ds.is_public = ds.is_public;
            existing_ds.weight_score = ds.weight_score;
            existing_ds.ddl_script.clone_from(&ds.ddl_script);
            existing_ds.seed_script.clone_from(&ds.seed_script);
            existing_ds.id
        } else {
            let id = next_new_id;
            next_new_id += 1;
            datasets.push(ProblemDatasetRecord {
                id,
                environment_id: env_id,
                dialect: BANK_DIALECT,
                dataset_name: ds.name.clone(),
                schema_namespace: ds.schema_namespace.clone(),
                is_public: ds.is_public,
                weight_score: ds.weight_score,
                ddl_script: ds.ddl_script.clone(),
                seed_script: ds.seed_script.clone(),
            });
            id
        };
        ds_summaries.push(DatasetSummaryDto {
            id: ds_id,
            dataset_name: ds.name.clone(),
            is_public: ds.is_public,
            weight_score: ds.weight_score,
        });
    }

    for problem in problems.values_mut() {
        if problem.environment_id == env_id {
            problem.allowed_tables.clone_from(&compiled.tables);
        }
    }

    let dataset_count = ds_summaries.len();
    Ok(EnvironmentSummaryDto {
        id: env_id,
        slug: compiled.slug.clone(),
        name: compiled.name.clone(),
        description_md: Some(compiled.description_md.clone()),
        allowed_tables: compiled.tables.clone(),
        is_bank: false,
        is_custom: true,
        created_by,
        dataset_count,
        datasets: ds_summaries,
        affected_problems: Vec::new(),
    })
}

async fn revalidate_environment_problems(
    state: &AppState,
    env_id: i64,
) -> Result<Vec<AffectedProblemCheckDto>, ApiError> {
    let problems = if let Some(ref db) = state.db {
        db.list_problems_by_environment(env_id)
            .await
            .map_err(db_err)?
    } else {
        let mut list: Vec<ProblemRecord> = read_lock(&state.problems)
            .values()
            .filter(|p| p.environment_id == env_id)
            .cloned()
            .collect();
        list.sort_by_key(|p| p.id);
        list
    };

    if problems.is_empty() {
        return Ok(Vec::new());
    }

    let datasets = state
        .load_datasets_for_problem(env_id, BANK_DIALECT)
        .await
        .map_err(db_err)?;
    let mut results = Vec::with_capacity(problems.len());

    for problem in &problems {
        state.invalidate_problem_reference_cache(problem.id);
        let spec = problem.to_problem_spec();
        let sol_sql = spec
            .solution_queries
            .get(BANK_DIALECT.as_str())
            .or_else(|| spec.solution_queries.get("default"))
            .or_else(|| spec.solution_queries.values().next())
            .map(String::as_str)
            .unwrap_or_default();

        if let Err(err) = verify_and_rewrite(sol_sql, &spec, BANK_DIALECT, "sj_env_check") {
            results.push(AffectedProblemCheckDto {
                slug: problem.slug.clone(),
                code: problem.code.clone(),
                title: problem.title.clone(),
                ok: false,
                error: Some(vi_sql_error(&err.to_string())),
            });
            continue;
        }
        if let Some(check_sql) = spec
            .verification_queries
            .as_ref()
            .and_then(|m| m.get(BANK_DIALECT.as_str()).or_else(|| m.values().next()))
        {
            if let Err(err) = verify_and_rewrite(check_sql, &spec, BANK_DIALECT, "sj_env_check") {
                results.push(AffectedProblemCheckDto {
                    slug: problem.slug.clone(),
                    code: problem.code.clone(),
                    title: problem.title.clone(),
                    ok: false,
                    error: Some(vi_sql_error(&err.to_string())),
                });
                continue;
            }
        }

        if !datasets.is_empty() && state.endpoints.mssql.is_some() {
            if let Err((_, _, msg)) = verify_solution_on_datasets(state, &spec, &datasets).await {
                results.push(AffectedProblemCheckDto {
                    slug: problem.slug.clone(),
                    code: problem.code.clone(),
                    title: problem.title.clone(),
                    ok: false,
                    error: Some(msg),
                });
                continue;
            }
        }

        results.push(AffectedProblemCheckDto {
            slug: problem.slug.clone(),
            code: problem.code.clone(),
            title: problem.title.clone(),
            ok: true,
            error: None,
        });
    }

    Ok(results)
}

async fn save_environment_inner(
    state: &AppState,
    subadmin: &SubadminUser,
    mut payload: SaveEnvironmentRequest,
    forced_slug: Option<&str>,
) -> Result<EnvironmentSummaryDto, ApiError> {
    let allow_update = forced_slug.is_some();
    if let Some(s) = forced_slug {
        payload.slug = s.to_string();
    }

    let mut compiled_patches = Vec::new();
    let mut stored_patches = Vec::new();
    for (idx, h) in payload.hidden_patches.into_iter().enumerate() {
        let name = h.name.trim().to_string();
        let sql = h.sql.trim().to_string();
        if name.is_empty() && sql.is_empty() {
            continue;
        }
        if name.is_empty() || sql.is_empty() {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_HIDDEN_PATCH",
                format!(
                    "Bản vá ẩn #{} phải có đầy đủ cả tên và SQL (hoặc xoá bỏ bản vá trống).",
                    idx + 1
                ),
            ));
        }
        compiled_patches.push((name.clone(), sql.clone()));
        stored_patches.push(HiddenPatchDto { name, sql });
    }

    let schema_sql = payload.schema_sql;
    let data_sql = payload.data_sql;
    let constraints_sql = payload
        .constraints_sql
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let compiled = compile_environment(
        EnvironmentCompileInput {
            slug: payload.slug.trim().to_string(),
            name: payload.name,
            description_md: payload.description_md,
            schema_sql: schema_sql.clone(),
            data_sql: data_sql.clone(),
            constraints_sql: constraints_sql.clone(),
            hidden_patches: compiled_patches,
        },
        CUSTOM_NAMESPACE_PREFIX,
    )
    .map_err(|e| api_error(StatusCode::BAD_REQUEST, "INVALID_ENVIRONMENT", e))?;

    let mut dto = if let Some(ref db) = state.db {
        match db
            .save_custom_environment(
                &compiled,
                &schema_sql,
                &data_sql,
                constraints_sql.as_deref(),
                &stored_patches,
                subadmin.0.id,
                subadmin.0.role,
                allow_update,
            )
            .await
            .map_err(db_err)?
        {
            Ok(dto) => dto,
            Err((status, err_code, message)) => {
                return Err(api_error(
                    StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
                    err_code,
                    message,
                ));
            }
        }
    } else {
        save_environment_in_memory(
            state,
            &compiled,
            &schema_sql,
            &data_sql,
            constraints_sql.as_deref(),
            stored_patches,
            subadmin.0.id,
            subadmin.0.role,
            allow_update,
        )?
    };

    if allow_update {
        dto.affected_problems = revalidate_environment_problems(state, dto.id).await?;
    }

    Ok(dto)
}

/// POST /api/v1/subadmin/environments — create a new custom SQL environment (rejects duplicate slugs with 409).
pub async fn create_environment(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Json(payload): Json<SaveEnvironmentRequest>,
) -> Result<(StatusCode, Json<EnvironmentSummaryDto>), ApiError> {
    let dto = save_environment_inner(&state, &subadmin, payload, None).await?;
    Ok((StatusCode::CREATED, Json(dto)))
}

/// PUT /api/v1/subadmin/environments/:slug — update an existing custom SQL environment in place and re-validate dependent problems.
pub async fn update_environment(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
    Json(payload): Json<SaveEnvironmentRequest>,
) -> Result<Json<EnvironmentSummaryDto>, ApiError> {
    let dto = save_environment_inner(&state, &subadmin, payload, Some(&slug)).await?;
    Ok(Json(dto))
}

/// GET /api/v1/subadmin/problems — list teacher-owned problems (or all problems for admins) including drafts.
pub async fn list_editable_problems(
    State(state): State<AppState>,
    subadmin: SubadminUser,
) -> Result<Json<Vec<EditableProblemSummaryDto>>, ApiError> {
    let is_admin = subadmin.0.role.is_admin();
    let bank_envs = state.bank_environment_ids().await.map_err(db_err)?;
    let records = if let Some(ref db) = state.db {
        db.list_editable_problems(subadmin.0.id, is_admin)
            .await
            .map_err(db_err)?
    } else {
        let mut list: Vec<ProblemRecord> = read_lock(&state.problems)
            .values()
            .filter(|p| is_admin || p.created_by == Some(subadmin.0.id))
            .cloned()
            .collect();
        list.sort_by_key(|p| p.id);
        list
    };

    let list = records
        .into_iter()
        .map(|p| {
            let is_bank =
                state.is_bank_problem_slug(&p.slug) || bank_envs.contains(&p.environment_id);
            EditableProblemSummaryDto {
                id: p.id,
                code: p.code,
                slug: p.slug,
                title: p.title,
                environment_slug: p.environment_slug,
                is_bank,
                is_visible: p.is_visible,
                created_by: p.created_by,
                difficulty: p.difficulty,
                mode: p.mode,
            }
        })
        .collect();
    Ok(Json(list))
}

/// GET /api/v1/subadmin/problems/:slug — fetch full problem definition (solution + wrong samples) for teacher editing.
pub async fn get_problem_for_editor(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
) -> Result<Json<ProblemEditorDto>, ApiError> {
    let dto = if let Some(ref db) = state.db {
        let mut dto = db
            .get_problem_for_editor(&slug)
            .await
            .map_err(db_err)?
            .ok_or_else(|| {
                api_error(
                    StatusCode::NOT_FOUND,
                    "PROBLEM_NOT_FOUND",
                    format!("Không tìm thấy đề '{slug}'."),
                )
            })?;
        dto.is_bank = dto.is_bank || state.is_bank_problem_slug(&dto.slug);
        dto
    } else {
        let bank_envs = state.bank_environment_ids().await.map_err(db_err)?;
        let problems = read_lock(&state.problems);
        let p = problems.get(&slug).ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "PROBLEM_NOT_FOUND",
                format!("Không tìm thấy đề '{slug}'."),
            )
        })?;
        let is_bank = state.is_bank_problem_slug(&p.slug) || bank_envs.contains(&p.environment_id);
        let wrong_map = read_lock(&state.problem_wrong_solutions);
        let wrong_solutions = wrong_map.get(&p.id).cloned().unwrap_or_default();

        let solution_sql = p
            .solution_queries
            .get(BANK_DIALECT.as_str())
            .or_else(|| p.solution_queries.get("default"))
            .or_else(|| p.solution_queries.values().next())
            .cloned()
            .unwrap_or_default();
        let check_query = p.verification_queries.as_ref().and_then(|map| {
            map.get(BANK_DIALECT.as_str())
                .or_else(|| map.get("default"))
                .or_else(|| map.values().next())
                .cloned()
        });

        ProblemEditorDto {
            id: p.id,
            code: p.code.clone(),
            slug: p.slug.clone(),
            title: p.title.clone(),
            environment_slug: p.environment_slug.clone(),
            is_bank,
            is_visible: p.is_visible,
            created_by: p.created_by,
            difficulty: p.difficulty.clone(),
            mode: p.mode,
            statement_md: p.statement_md.clone(),
            hint_md: p.hint_md.clone(),
            editorial_md: p.editorial_md.clone(),
            strict_order: p.strict_order,
            case_sensitive_cols: p.case_sensitive_cols,
            float_epsilon: p.float_epsilon,
            time_limit_ms: p.time_limit_ms,
            forbidden_ast_keywords: p.forbidden_ast_keywords.clone(),
            tags: p.tags.iter().map(|t| t.slug.clone()).collect(),
            solution_sql,
            check_query,
            wrong_solutions,
        }
    };

    if !dto.is_bank && !subadmin.0.role.is_admin() && dto.created_by != Some(subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ người tạo đề hoặc quản trị viên mới được xem và chỉnh sửa đề này.",
        ));
    }

    Ok(Json(dto))
}

fn build_temp_problem_spec(draft: &ValidatedDraft, allowed_tables: Vec<String>) -> ProblemSpec {
    ProblemSpec {
        id: 0,
        slug: draft.slug.clone(),
        title: draft.title.clone(),
        mode: draft.mode,
        strict_order: draft.strict_order,
        case_sensitive_cols: false,
        column_name_mode: ColumnNameMode::Ignore,
        trim_trailing_space: true,
        float_epsilon: draft.float_epsilon,
        time_limit_ms: draft.time_limit_ms.max(100) as u64,
        max_rows_limit: 100_000,
        allowed_tables,
        forbidden_ast_keywords: draft.forbidden.clone(),
        solution_queries: HashMap::from([(
            BANK_DIALECT.as_str().to_string(),
            draft.solution_sql.clone(),
        )]),
        verification_queries: draft
            .check_query
            .as_ref()
            .map(|q| HashMap::from([(BANK_DIALECT.as_str().to_string(), q.clone())])),
    }
}

struct PreparedDatasetRef {
    dataset: ProblemDatasetRecord,
    scripts: DatasetScripts,
    ref_out: ReferenceOutput,
}

async fn verify_solution_on_datasets(
    state: &AppState,
    spec: &ProblemSpec,
    datasets: &[ProblemDatasetRecord],
) -> Result<
    (
        Vec<DatasetVerifyResult>,
        Vec<PreparedDatasetRef>,
        Vec<String>,
    ),
    (StatusCode, &'static str, String),
> {
    let mut warnings = Vec::new();
    let mut dataset_results = Vec::with_capacity(datasets.len());
    let mut prepared_refs = Vec::with_capacity(datasets.len());

    for ds in datasets {
        let _permit = state
            .sandbox_gate
            .acquire(SandboxKind::DryRun, None)
            .await
            .map_err(|_| {
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    "SANDBOX_BUSY",
                    "Hàng đợi SQL Server đang bận, thử lại sau vài giây.".to_string(),
                )
            })?;
        let scripts = DatasetScripts::new(&ds.ddl_script, &ds.seed_script);
        let ref_out = generate_reference(spec, BANK_DIALECT, &scripts, ds.id, &state.endpoints)
            .await
            .map_err(|e| {
                (
                    StatusCode::BAD_REQUEST,
                    "SOLUTION_EXECUTION_FAILED",
                    format!("Lời giải mẫu lỗi trên {}: {e}", ds.dataset_name),
                )
            })?;

        if ds.is_public && ref_out.row_count == 0 {
            warnings.push("Lời giải mẫu trả về 0 dòng trên Bộ công khai.".to_string());
        }
        dataset_results.push(DatasetVerifyResult {
            dataset_id: ds.id,
            dataset_name: ds.dataset_name.clone(),
            is_public: ds.is_public,
            row_count: ref_out.row_count,
            columns: ref_out.columns.clone(),
            preview: ref_out.preview.clone().unwrap_or_default(),
            execution_time_ms: ref_out.execution_time_ms,
        });
        prepared_refs.push(PreparedDatasetRef {
            dataset: ds.clone(),
            scripts,
            ref_out,
        });
    }

    Ok((dataset_results, prepared_refs, warnings))
}

fn wrong_ast_error_result(
    name: &str,
    err: &FulgorError,
    has_sandbox: bool,
) -> (WrongVerifyResult, bool) {
    match err {
        FulgorError::SyntaxError(msg) => (
            WrongVerifyResult {
                name: name.to_string(),
                caught: false,
                verdict: "SyntaxError".to_string(),
                caught_on: None,
                error: Some(format!(
                    "Bài sai mẫu bị lỗi cú pháp, hãy sửa lại bài sai: {msg}"
                )),
            },
            true,
        ),
        _ => (
            WrongVerifyResult {
                name: name.to_string(),
                caught: true,
                verdict: "AstRejected".to_string(),
                caught_on: Some(if has_sandbox {
                    "AST Firewall".to_string()
                } else {
                    "Kiểm tra AST".to_string()
                }),
                error: Some(vi_sql_error(&err.to_string())),
            },
            false,
        ),
    }
}

/// POST /api/v1/subadmin/problems/verify — validate draft, run solution.sql across datasets to preview expected answers, and verify wrong/*.sql traps.
pub async fn verify_problem_draft(
    State(state): State<AppState>,
    _subadmin: SubadminUser,
    Json(payload): Json<ProblemDraftRequest>,
) -> Result<Json<ProblemVerifyResponse>, ApiError> {
    let env_slug = payload.environment_slug.trim().to_string();
    let env = load_env_record(&state, &env_slug).await?.ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "ENVIRONMENT_NOT_FOUND",
            format!("Không tìm thấy môi trường '{env_slug}'."),
        )
    })?;

    let draft = validate_draft(payload, env.allowed_tables.clone(), false)?;
    let spec = build_temp_problem_spec(&draft, env.allowed_tables.clone());
    let datasets = state
        .load_datasets_for_problem(env.id, BANK_DIALECT)
        .await
        .map_err(db_err)?;

    let mut wrong_results = Vec::new();

    if datasets.is_empty() || state.endpoints.mssql.is_none() {
        let mut warnings = vec![if datasets.is_empty() {
            "Môi trường chưa có bộ dữ liệu MSSQL nào nên chưa thể sinh đáp án tự động.".to_string()
        } else {
            "SQL Server sandbox chưa được cấu hình; mới kiểm tra cú pháp & AST.".to_string()
        }];

        let mut syntax_errors = 0usize;
        for w in &draft.wrong_solutions {
            match verify_and_rewrite(&w.sql_code, &spec, BANK_DIALECT, "sj_verify_wrong") {
                Ok(_) => wrong_results.push(WrongVerifyResult {
                    name: w.name.clone(),
                    caught: false,
                    verdict: "NotRun".to_string(),
                    caught_on: None,
                    error: None,
                }),
                Err(err) => {
                    let (res, is_syntax) = wrong_ast_error_result(&w.name, &err, false);
                    if is_syntax {
                        syntax_errors += 1;
                    }
                    wrong_results.push(res);
                }
            }
        }
        if syntax_errors > 0 {
            warnings.push(format!(
                "Có {syntax_errors} bài sai mẫu bị lỗi cú pháp, hãy sửa lại bài sai."
            ));
        }

        return Ok(Json(ProblemVerifyResponse {
            valid: syntax_errors == 0,
            sandbox_executed: false,
            warnings,
            datasets: Vec::new(),
            wrong_results,
        }));
    }

    let (dataset_results, prepared_refs, mut warnings) =
        verify_solution_on_datasets(&state, &spec, &datasets)
            .await
            .map_err(|(status, code, msg)| api_error(status, code, msg))?;

    if prepared_refs.len() > 1 {
        let pub_sorted = {
            let mut h = prepared_refs[0].ref_out.hashes.clone();
            h.sort_unstable();
            h
        };
        let all_identical = prepared_refs.iter().skip(1).all(|prep| {
            let mut h = prep.ref_out.hashes.clone();
            h.sort_unstable();
            h == pub_sorted
        });
        if all_identical {
            warnings.push(
                "Kết quả của mọi bộ ẩn đang giống hệt Bộ công khai (bộ ẩn chưa bẫy được bài chép cứng đáp án)."
                    .to_string(),
            );
        }
    }

    let mut uncaught = 0usize;
    let mut syntax_errors = 0usize;
    for w in &draft.wrong_solutions {
        let mut matched_result: Option<WrongVerifyResult> = None;

        for prep in &prepared_refs {
            let ds = &prep.dataset;
            let ns = Namespace::new();
            let verified_sql =
                match verify_and_rewrite(&w.sql_code, &spec, BANK_DIALECT, ns.as_str()) {
                    Ok((sql, _)) => sql,
                    Err(e) => {
                        let (res, is_syntax) = wrong_ast_error_result(&w.name, &e, true);
                        if is_syntax {
                            syntax_errors += 1;
                        }
                        matched_result = Some(res);
                        break;
                    }
                };

            let _permit = state
                .sandbox_gate
                .acquire(SandboxKind::DryRun, None)
                .await
                .map_err(|_| {
                    api_error(
                        StatusCode::TOO_MANY_REQUESTS,
                        "SANDBOX_BUSY",
                        "Hàng đợi SQL Server đang bận, thử lại sau vài giây.",
                    )
                })?;

            let ds_spec = DatasetSpec {
                id: ds.id,
                problem_id: spec.id,
                dialect: BANK_DIALECT,
                schema_namespace: ns.as_str().to_string(),
                is_public: ds.is_public,
                weight_score: ds.weight_score,
                ddl_script: prep.scripts.ddl.render(&ns, BANK_DIALECT),
                seed_script: prep.scripts.seed.render(&ns, BANK_DIALECT),
                expected_columns: prep.ref_out.columns.clone(),
                expected_row_count: prep.ref_out.row_count,
                expected_hashes: prep.ref_out.hashes.clone(),
                expected_preview: prep.ref_out.preview.clone(),
            };

            match execute_sandbox(verified_sql, spec.clone(), ds_spec, &state.endpoints).await {
                Ok(out) if out.verdict == Verdict::Accepted => {}
                Ok(out) => {
                    matched_result = Some(WrongVerifyResult {
                        name: w.name.clone(),
                        caught: true,
                        verdict: format!("{:?}", out.verdict),
                        caught_on: Some(ds.dataset_name.clone()),
                        error: out.message,
                    });
                    break;
                }
                Err(e) => {
                    matched_result = Some(WrongVerifyResult {
                        name: w.name.clone(),
                        caught: true,
                        verdict: "RuntimeError".to_string(),
                        caught_on: Some(ds.dataset_name.clone()),
                        error: Some(e.to_string()),
                    });
                    break;
                }
            }
        }

        if let Some(res) = matched_result {
            wrong_results.push(res);
        } else {
            uncaught += 1;
            wrong_results.push(WrongVerifyResult {
                name: w.name.clone(),
                caught: false,
                verdict: "Accepted".to_string(),
                caught_on: None,
                error: Some("Bài sai này vẫn đạt Accepted trên tất cả các bộ dữ liệu.".to_string()),
            });
        }
    }

    if syntax_errors > 0 {
        warnings.push(format!(
            "Có {syntax_errors} bài sai mẫu bị lỗi cú pháp, hãy sửa lại bài sai."
        ));
    }
    if uncaught > 0 {
        warnings.push(format!(
            "Có {uncaught} bài sai mẫu chưa bị bắt (vẫn ra Accepted)."
        ));
    }

    Ok(Json(ProblemVerifyResponse {
        valid: uncaught == 0 && syntax_errors == 0,
        sandbox_executed: true,
        warnings,
        datasets: dataset_results,
        wrong_results,
    }))
}

async fn save_problem_inner(
    state: &AppState,
    subadmin: &SubadminUser,
    payload: ProblemDraftRequest,
    forced_slug: Option<&str>,
) -> Result<ProblemEditorDto, ApiError> {
    let allow_overwrite = forced_slug.is_some();
    let mut payload = payload;
    if let Some(s) = forced_slug {
        payload.slug = s.to_string();
    }
    let env_slug = payload.environment_slug.trim().to_string();
    let env = load_env_record(state, &env_slug).await?.ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "ENVIRONMENT_NOT_FOUND",
            format!("Không tìm thấy môi trường '{env_slug}'."),
        )
    })?;

    let draft = validate_draft(payload, env.allowed_tables.clone(), true)?;
    let is_bank_slug = state.is_bank_problem_slug(&draft.slug);

    // Run reference solution against all environment datasets when MSSQL sandbox is active (#68).
    let datasets = state
        .load_datasets_for_problem(env.id, BANK_DIALECT)
        .await
        .map_err(db_err)?;
    if !datasets.is_empty() && state.endpoints.mssql.is_some() {
        let spec = build_temp_problem_spec(&draft, env.allowed_tables.clone());
        verify_solution_on_datasets(state, &spec, &datasets)
            .await
            .map_err(|(status, code, msg)| api_error(status, code, msg))?;
    }

    if let Some(ref db) = state.db {
        return match db
            .upsert_teacher_problem(
                &draft.code,
                &draft.slug,
                &draft.title,
                &draft.environment_slug,
                &draft.difficulty,
                draft.mode,
                &draft.statement_md,
                draft.hint_md.as_deref(),
                draft.editorial_md.as_deref(),
                draft.strict_order,
                draft.float_epsilon,
                draft.time_limit_ms,
                &draft.forbidden,
                &draft.tags,
                &draft.solution_sql,
                draft.check_query.as_deref(),
                &draft.wrong_solutions,
                subadmin.0.id,
                subadmin.0.role,
                draft.is_visible,
                is_bank_slug,
                allow_overwrite,
            )
            .await
            .map_err(db_err)?
        {
            Ok(dto) => {
                state.invalidate_problem_reference_cache(dto.id);
                Ok(dto)
            }
            Err((status, err_code, message)) => Err(api_error(
                StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
                err_code,
                message,
            )),
        };
    }

    let bank_envs = state.bank_environment_ids().await.map_err(db_err)?;
    let mut problems = write_lock(&state.problems);
    let existing = problems.get(&draft.slug).cloned();
    let existing_in_bank_env = existing
        .as_ref()
        .is_some_and(|p| bank_envs.contains(&p.environment_id));
    if bank_envs.contains(&env.id) || is_bank_slug || existing_in_bank_env {
        return Err(api_error(
            StatusCode::CONFLICT,
            "BANK_PROBLEM_PROTECTED",
            format!(
                "Đề '{}' hoặc môi trường '{}' thuộc problem-bank/, không thể sửa từ giao diện web.",
                draft.slug, draft.environment_slug
            ),
        ));
    }
    if allow_overwrite {
        let Some(ref ex) = existing else {
            return Err(api_error(
                StatusCode::NOT_FOUND,
                "PROBLEM_NOT_FOUND",
                format!("Không tìm thấy đề '{}'.", draft.slug),
            ));
        };
        if !subadmin.0.role.is_admin() && ex.created_by != Some(subadmin.0.id) {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Chỉ người tạo đề hoặc quản trị viên mới được chỉnh sửa đề này.",
            ));
        }
    } else if existing.is_some() {
        return Err(api_error(
            StatusCode::CONFLICT,
            "PROBLEM_SLUG_EXISTS",
            format!(
                "Slug đề '{}' đã tồn tại. Vui lòng chọn slug khác hoặc sửa đề hiện có.",
                draft.slug
            ),
        ));
    }
    let code_conflict = problems
        .values()
        .any(|p| p.code.eq_ignore_ascii_case(&draft.code) && p.slug != draft.slug);
    if code_conflict {
        return Err(api_error(
            StatusCode::CONFLICT,
            "PROBLEM_CODE_EXISTS",
            format!("Mã đề '{}' đã được dùng ở một đề khác.", draft.code),
        ));
    }

    let next_id = existing.as_ref().map_or_else(
        || problems.values().map(|p| p.id).max().unwrap_or(0) + 1,
        |p| p.id,
    );
    let is_visible = draft
        .is_visible
        .unwrap_or_else(|| existing.as_ref().is_some_and(|p| p.is_visible));
    let created_by = existing
        .as_ref()
        .and_then(|p| p.created_by)
        .or(Some(subadmin.0.id));

    let tags: Vec<TagDto> = draft
        .tags
        .iter()
        .enumerate()
        .map(|(i, slug)| TagDto {
            id: i32::try_from(i + 1).unwrap_or(1),
            slug: slug.clone(),
            name: tag_display_name(slug),
            color_hex: "#3B82F6".to_string(),
        })
        .collect();

    let solution_queries = HashMap::from([(
        BANK_DIALECT.as_str().to_string(),
        draft.solution_sql.clone(),
    )]);
    let verification_queries = draft
        .check_query
        .as_ref()
        .map(|q| HashMap::from([(BANK_DIALECT.as_str().to_string(), q.clone())]));

    let record = ProblemRecord {
        id: next_id,
        code: draft.code.clone(),
        slug: draft.slug.clone(),
        title: draft.title.clone(),
        environment_id: env.id,
        environment_slug: env.slug,
        difficulty: draft.difficulty.clone(),
        mode: draft.mode,
        statement_md: draft.statement_md.clone(),
        hint_md: draft.hint_md.clone(),
        editorial_md: draft.editorial_md.clone(),
        strict_order: draft.strict_order,
        case_sensitive_cols: false,
        trim_trailing_space: true,
        float_epsilon: draft.float_epsilon,
        time_limit_ms: draft.time_limit_ms.max(100) as u64,
        max_rows_limit: 100_000,
        allowed_tables: env.allowed_tables,
        forbidden_ast_keywords: draft.forbidden.clone(),
        solution_queries,
        verification_queries,
        total_points: 100,
        accepted_count: existing.as_ref().map_or(0, |p| p.accepted_count),
        submission_count: existing.as_ref().map_or(0, |p| p.submission_count),
        is_visible,
        created_by,
        tags,
        starter_queries: HashMap::new(),
    };
    problems.insert(draft.slug.clone(), record);
    drop(problems);

    let mut wrong_map = write_lock(&state.problem_wrong_solutions);
    wrong_map.insert(next_id, draft.wrong_solutions.clone());
    drop(wrong_map);

    state.invalidate_problem_reference_cache(next_id);

    Ok(ProblemEditorDto {
        id: next_id,
        code: draft.code,
        slug: draft.slug,
        title: draft.title,
        environment_slug: draft.environment_slug,
        is_bank: false,
        is_visible,
        created_by,
        difficulty: draft.difficulty,
        mode: draft.mode,
        statement_md: draft.statement_md,
        hint_md: draft.hint_md,
        editorial_md: draft.editorial_md,
        strict_order: draft.strict_order,
        case_sensitive_cols: false,
        float_epsilon: draft.float_epsilon,
        time_limit_ms: draft.time_limit_ms.max(100) as u64,
        forbidden_ast_keywords: draft.forbidden,
        tags: draft.tags,
        solution_sql: draft.solution_sql,
        check_query: draft.check_query,
        wrong_solutions: draft.wrong_solutions,
    })
}

/// POST /api/v1/subadmin/problems — create a new teacher-authored problem (defaults to hidden draft; rejects duplicate slugs with 409).
pub async fn create_problem(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Json(payload): Json<ProblemDraftRequest>,
) -> Result<(StatusCode, Json<ProblemEditorDto>), ApiError> {
    let dto = save_problem_inner(&state, &subadmin, payload, None).await?;
    Ok((StatusCode::CREATED, Json(dto)))
}

/// PUT /api/v1/subadmin/problems/:slug — update an existing problem definition.
pub async fn update_problem(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
    Json(payload): Json<ProblemDraftRequest>,
) -> Result<Json<ProblemEditorDto>, ApiError> {
    let dto = save_problem_inner(&state, &subadmin, payload, Some(&slug)).await?;
    Ok(Json(dto))
}

/// PATCH /api/v1/subadmin/problems/:slug/visibility — toggle draft vs public visibility for a teacher-authored problem.
pub async fn set_problem_visibility(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
    Json(payload): Json<VisibilityRequest>,
) -> Result<Json<VisibilityResponse>, ApiError> {
    let is_bank_slug = state.is_bank_problem_slug(&slug);

    if payload.is_visible && state.endpoints.mssql.is_some() {
        let problem = state
            .load_problem_by_slug(&slug)
            .await
            .map_err(db_err)?
            .ok_or_else(|| {
                api_error(
                    StatusCode::NOT_FOUND,
                    "PROBLEM_NOT_FOUND",
                    format!("Không tìm thấy đề '{slug}'."),
                )
            })?;
        let datasets = state
            .load_datasets_for_problem(problem.environment_id, BANK_DIALECT)
            .await
            .map_err(db_err)?;
        if !datasets.is_empty() {
            let spec = problem.to_problem_spec();
            verify_solution_on_datasets(&state, &spec, &datasets)
                .await
                .map_err(|(status, code, msg)| api_error(status, code, msg))?;
        }
    }

    let updated = if let Some(ref db) = state.db {
        match db
            .set_problem_visibility(
                &slug,
                payload.is_visible,
                subadmin.0.id,
                subadmin.0.role,
                is_bank_slug,
            )
            .await
            .map_err(db_err)?
        {
            Ok(v) => v,
            Err((status, err_code, message)) => {
                return Err(api_error(
                    StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
                    err_code,
                    message,
                ));
            }
        }
    } else {
        let bank_envs = state.bank_environment_ids().await.map_err(db_err)?;
        let mut problems = write_lock(&state.problems);
        let p = problems.get_mut(&slug).ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "PROBLEM_NOT_FOUND",
                format!("Không tìm thấy đề '{slug}'."),
            )
        })?;
        if is_bank_slug || bank_envs.contains(&p.environment_id) {
            return Err(api_error(
                StatusCode::CONFLICT,
                "BANK_PROBLEM_PROTECTED",
                format!(
                    "Đề '{slug}' thuộc ngân hàng đề (problem-bank/), không thể ẩn hoặc sửa từ giao diện."
                ),
            ));
        }
        if !subadmin.0.role.is_admin() && p.created_by != Some(subadmin.0.id) {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Chỉ người tạo đề hoặc quản trị viên mới được đổi trạng thái hiển thị đề này.",
            ));
        }
        p.is_visible = payload.is_visible;
        p.is_visible
    };

    Ok(Json(VisibilityResponse {
        slug,
        is_visible: updated,
    }))
}
