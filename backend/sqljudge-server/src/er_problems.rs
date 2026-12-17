//! ER problem bank loading and authenticated grading endpoints.

use std::collections::HashSet;
use std::path::Path;

use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};

use crate::auth::{AuthUser, SubadminUser};
use crate::er_grader::{grade_er, parse_er, validate_er, ErGrade, ErModel};
use crate::errors::{api_error, ApiError};
use crate::state::{read_lock, write_lock, AppState};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ErProblem {
    pub slug: String,
    pub code: String,
    pub title: String,
    pub difficulty: String,
    pub tags: Vec<String>,
    pub statement: String,
    #[serde(skip_serializing)]
    pub answer_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    code: String,
    title: String,
    difficulty: String,
    tags: Vec<String>,
}

pub fn load_bank(root: &Path) -> Result<Vec<ErProblem>, String> {
    let dir = root.join("er");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut paths = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .map(|entry| entry.map(|e| e.path()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    let mut result = Vec::new();
    let mut codes = HashSet::new();
    for path in paths.into_iter().filter(|p| p.is_dir()) {
        let slug = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Invalid ER slug")?
            .to_owned();
        if !crate::problem_bank::is_valid_slug(&slug) {
            return Err(format!("Invalid ER slug: {slug}"));
        }
        let read = |name: &str| {
            std::fs::read_to_string(path.join(name))
                .map_err(|e| format!("{}: {e}", path.join(name).display()))
        };
        let meta: Metadata =
            toml::from_str(&read("problem.toml")?).map_err(|e| format!("{slug}: {e}"))?;
        let statement = read("statement.md")?;
        let answer_key = read("key.er")?;
        if meta.code.trim().is_empty()
            || meta.title.trim().is_empty()
            || statement.trim().is_empty()
            || !matches!(meta.difficulty.as_str(), "easy" | "medium" | "hard")
            || !codes.insert(meta.code.clone())
        {
            return Err(format!("Invalid or duplicate ER metadata: {slug}"));
        }
        let key = parse_er(&answer_key).map_err(|e| format!("Invalid ER key {slug}: {e}"))?;
        if !valid_key(&key) {
            return Err(format!("Invalid ER key: {slug}"));
        }
        result.push(ErProblem {
            slug,
            code: meta.code,
            title: meta.title,
            difficulty: meta.difficulty,
            tags: meta.tags,
            statement,
            answer_key,
        });
    }
    Ok(result)
}
fn valid_key(key: &ErModel) -> bool {
    !key.entities.is_empty()
        && key.entities.len() <= 100
        && key.rels.len() <= 100
        && key.entities.iter().all(|entity| entity.attrs.len() <= 100)
        && key
            .rels
            .iter()
            .all(|rel| rel.attrs.len() <= 100 && rel.ends.len() <= 16)
        && validate_er(key)
}

pub async fn install_bank(state: &AppState, problems: Vec<ErProblem>) -> Result<(), String> {
    if let Some(db) = &state.db {
        let mut client = db.client().await?;
        let tx = client.transaction().await.map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE er_problems SET is_visible = FALSE WHERE bank_managed",
            &[],
        )
        .await
        .map_err(|e| e.to_string())?;
        for p in &problems {
            let changed = tx.execute("INSERT INTO er_problems (slug, code, title, difficulty, tags, statement, answer_key, bank_managed, is_visible) VALUES ($1,$2,$3,$4,$5,$6,$7,TRUE,TRUE) ON CONFLICT (slug) DO UPDATE SET code=EXCLUDED.code,title=EXCLUDED.title,difficulty=EXCLUDED.difficulty,tags=EXCLUDED.tags,statement=EXCLUDED.statement,answer_key=EXCLUDED.answer_key,is_visible=TRUE WHERE er_problems.bank_managed", &[&p.slug, &p.code, &p.title, &p.difficulty, &p.tags, &p.statement, &p.answer_key]).await.map_err(|e| e.to_string())?;
            if changed == 0 {
                return Err(format!(
                    "ER bank slug {} conflicts with an authored problem",
                    p.slug
                ));
            }
        }
        tx.commit().await.map_err(|e| e.to_string())?;
    } else {
        *write_lock(&state.er_problems) =
            problems.into_iter().map(|p| (p.slug.clone(), p)).collect();
    }
    Ok(())
}

fn internal(error: impl std::fmt::Display) -> ApiError {
    tracing::error!("ER problem storage error: {error}");
    api_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "ER_STORAGE_ERROR",
        "Could not access ER problems",
    )
}

fn from_row(row: &tokio_postgres::Row) -> ErProblem {
    ErProblem {
        slug: row.get(0),
        code: row.get(1),
        title: row.get(2),
        difficulty: row.get(3),
        tags: row.get(4),
        statement: row.get(5),
        answer_key: row.get(6),
    }
}

async fn fetch(state: &AppState, slug: &str) -> Result<Option<ErProblem>, ApiError> {
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        let row = client.query_opt("SELECT slug,code,title,difficulty,tags,statement,answer_key FROM er_problems WHERE slug=$1 AND is_visible", &[&slug]).await.map_err(internal)?;
        Ok(row.as_ref().map(from_row))
    } else {
        Ok(read_lock(&state.er_problems).get(slug).cloned())
    }
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<ErProblem>>, ApiError> {
    let mut problems = if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        client.query("SELECT slug,code,title,difficulty,tags,statement,answer_key FROM er_problems WHERE is_visible ORDER BY code", &[]).await.map_err(internal)?.iter().map(from_row).collect()
    } else {
        read_lock(&state.er_problems)
            .values()
            .cloned()
            .collect::<Vec<_>>()
    };
    problems.sort_by(|a, b| a.code.cmp(&b.code));
    Ok(Json(problems))
}

fn not_found() -> ApiError {
    api_error(
        StatusCode::NOT_FOUND,
        "ER_PROBLEM_NOT_FOUND",
        "ER problem not found",
    )
}

pub async fn create(
    State(state): State<AppState>,
    _user: SubadminUser,
    Json(problem): Json<ErProblem>,
) -> Result<(StatusCode, Json<ErProblem>), ApiError> {
    if !crate::problem_bank::is_valid_slug(&problem.slug)
        || problem.code.trim().is_empty()
        || problem.code.len() > 30
        || problem.title.trim().is_empty()
        || problem.statement.trim().is_empty()
        || !matches!(problem.difficulty.as_str(), "easy" | "medium" | "hard")
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_ER_PROBLEM",
            "Invalid ER problem metadata",
        ));
    }
    let key = parse_er(&problem.answer_key)
        .map_err(|e| api_error(StatusCode::BAD_REQUEST, "INVALID_ER_KEY", e.to_string()))?;
    if !valid_key(&key) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_ER_KEY",
            "The ER answer contains validation errors",
        ));
    }
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        let inserted = client.execute("INSERT INTO er_problems (slug,code,title,difficulty,tags,statement,answer_key) VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING", &[&problem.slug, &problem.code, &problem.title, &problem.difficulty, &problem.tags, &problem.statement, &problem.answer_key]).await.map_err(internal)?;
        if inserted == 0 {
            return Err(api_error(
                StatusCode::CONFLICT,
                "ER_PROBLEM_EXISTS",
                "ER slug or code already exists",
            ));
        }
    } else {
        let mut problems = write_lock(&state.er_problems);
        if problems
            .values()
            .any(|p| p.slug == problem.slug || p.code == problem.code)
        {
            return Err(api_error(
                StatusCode::CONFLICT,
                "ER_PROBLEM_EXISTS",
                "ER slug or code already exists",
            ));
        }
        problems.insert(problem.slug.clone(), problem.clone());
    }
    Ok((StatusCode::CREATED, Json(problem)))
}

pub async fn detail(
    State(state): State<AppState>,
    AxumPath(slug): AxumPath<String>,
) -> Result<Json<ErProblem>, ApiError> {
    Ok(Json(fetch(&state, &slug).await?.ok_or_else(not_found)?))
}

pub async fn grade(
    State(state): State<AppState>,
    user: AuthUser,
    AxumPath(slug): AxumPath<String>,
    Json(model): Json<ErModel>,
) -> Result<Json<ErGrade>, ApiError> {
    let problem = fetch(&state, &slug).await?.ok_or_else(not_found)?;
    if model.entities.len() > 100
        || model.rels.len() > 100
        || model.entities.iter().any(|e| e.attrs.len() > 100)
        || model
            .rels
            .iter()
            .any(|r| r.attrs.len() > 100 || r.ends.len() > 16)
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "ER_MODEL_TOO_LARGE",
            "ER diagram exceeds the supported size",
        ));
    }
    let key = parse_er(&problem.answer_key).map_err(internal)?;
    let result = grade_er(&model, &key);
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        client.execute("INSERT INTO er_attempts (user_id, problem_slug) VALUES ($1,$2) ON CONFLICT DO NOTHING", &[&user.id, &slug]).await.map_err(internal)?;
    } else {
        write_lock(&state.er_attempts).insert((user.id, slug.clone()));
    }
    crate::practice::record(
        &state,
        crate::practice::PracticeRecord {
            user_id: user.id,
            kind: "er",
            exercise: slug,
            seed: 0,
            passed: i32::try_from(result.passed).unwrap_or(0),
            total: i32::try_from(result.total).unwrap_or(0),
            diagram: serde_json::to_value(&model).ok(),
        },
    )
    .await?;
    Ok(Json(result))
}

pub async fn key(
    State(state): State<AppState>,
    user: AuthUser,
    AxumPath(slug): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let problem = fetch(&state, &slug).await?.ok_or_else(not_found)?;
    let attempted = if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        client
            .query_opt(
                "SELECT 1 FROM er_attempts WHERE user_id=$1 AND problem_slug=$2",
                &[&user.id, &slug],
            )
            .await
            .map_err(internal)?
            .is_some()
    } else {
        read_lock(&state.er_attempts).contains(&(user.id, slug))
    };
    if !attempted {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "ER_ATTEMPT_REQUIRED",
            "Grade a diagram before viewing the answer",
        ));
    }
    Ok(Json(serde_json::json!({ "key": problem.answer_key })))
}
