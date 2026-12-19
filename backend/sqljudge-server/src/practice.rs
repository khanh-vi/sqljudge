//! Lưu kết quả ôn thi (phụ thuộc hàm, sơ đồ ER) và bộ đề cố định theo lớp (#56).
//! Đúng / sai luôn do server chấm; không nhận điểm từ trình duyệt.

use std::collections::{HashMap, HashSet};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use tokio_postgres::types::Json as Pg;

use crate::auth::AuthUser;
use crate::db::GradebookAccess;
use crate::errors::{api_error, ApiError};
use crate::fd::{check, generate, FdKind};
use crate::state::{read_lock, write_lock, AppState};

const MAX_ANSWER_BYTES: usize = 2000;
const MAX_SET_ITEMS: usize = 20;

#[derive(Debug, Clone)]
pub struct PracticeRecord {
    pub user_id: i64,
    pub kind: &'static str,
    pub exercise: String,
    pub seed: i64,
    pub passed: i32,
    pub total: i32,
    pub diagram: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct FdItem {
    pub kind: String,
    pub seed: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PracticeSet {
    pub id: i64,
    pub class_id: i64,
    pub title: String,
    pub items: Vec<FdItem>,
}

fn internal(error: impl std::fmt::Display) -> ApiError {
    tracing::error!("Practice storage error: {error}");
    api_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "PRACTICE_STORAGE_ERROR",
        "Không lưu được dữ liệu ôn thi.",
    )
}

fn invalid(message: &str) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, "INVALID_PRACTICE", message)
}

pub async fn record(state: &AppState, r: PracticeRecord) -> Result<(), ApiError> {
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        client
            .execute(
                "INSERT INTO practice_results (user_id, kind, exercise, seed, passed, total, diagram)
                 VALUES ($1,$2,$3,$4,$5,$6,$7)",
                &[&r.user_id, &r.kind, &r.exercise, &r.seed, &r.passed, &r.total, &r.diagram.map(Pg)],
            )
            .await
            .map_err(internal)?;
    } else {
        write_lock(&state.practice_results).push(r);
    }
    Ok(())
}

/// (người dùng, loại, bài, số đề) của các bài đã làm đúng.
type Solved = HashSet<(i64, String, String, i64)>;

async fn solved_by(state: &AppState, users: &[i64]) -> Result<Solved, ApiError> {
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        let rows = client
            .query(
                "SELECT DISTINCT user_id, kind, exercise, seed FROM practice_results
                 WHERE user_id = ANY($1) AND total > 0 AND passed = total",
                &[&users],
            )
            .await
            .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
            .collect())
    } else {
        Ok(read_lock(&state.practice_results)
            .iter()
            .filter(|r| users.contains(&r.user_id) && r.total > 0 && r.passed == r.total)
            .map(|r| (r.user_id, r.kind.to_string(), r.exercise.clone(), r.seed))
            .collect())
    }
}

#[derive(Debug, Deserialize)]
pub struct FdSubmission {
    pub kind: String,
    pub seed: u32,
    pub answer: String,
}

pub async fn submit_fd(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<FdSubmission>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if body.answer.len() > MAX_ANSWER_BYTES {
        return Err(invalid("Đáp án quá dài."));
    }
    let kind = FdKind::parse(&body.kind).ok_or_else(|| invalid("Dạng bài không hợp lệ."))?;
    let exercise = generate(body.seed, kind).ok_or_else(|| invalid("Số đề không hợp lệ."))?;
    let correct = check(&exercise, kind, &body.answer);
    record(
        &state,
        PracticeRecord {
            user_id: user.id,
            kind: "fd",
            exercise: body.kind,
            seed: i64::from(body.seed),
            passed: i32::from(correct),
            total: 1,
            diagram: None,
        },
    )
    .await?;
    Ok(Json(serde_json::json!({ "correct": correct })))
}

/// Các đề người đang đăng nhập đã làm đúng.
pub async fn progress(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<serde_json::Value>, ApiError> {
    let solved = solved_by(&state, &[user.id]).await?;
    let mut fd: Vec<FdItem> = Vec::new();
    let mut er: Vec<String> = Vec::new();
    for (_, kind, exercise, seed) in solved {
        if kind == "er" {
            er.push(exercise);
        } else if let Ok(seed) = u32::try_from(seed) {
            fd.push(FdItem {
                kind: exercise,
                seed,
            });
        }
    }
    fd.sort_by(|a, b| (&a.kind, a.seed).cmp(&(&b.kind, b.seed)));
    er.sort();
    Ok(Json(serde_json::json!({ "fd": fd, "er": er })))
}

/// Sơ đồ ER chấm gần nhất của người đang đăng nhập.
pub async fn er_diagram(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let diagram = if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        client
            .query_opt(
                "SELECT diagram FROM practice_results
                 WHERE user_id=$1 AND kind='er' AND exercise=$2 ORDER BY id DESC LIMIT 1",
                &[&user.id, &slug],
            )
            .await
            .map_err(internal)?
            .and_then(|r| r.get::<_, Option<Pg<serde_json::Value>>>(0))
            .map(|d| d.0)
    } else {
        read_lock(&state.practice_results)
            .iter()
            .rev()
            .find(|r| r.user_id == user.id && r.kind == "er" && r.exercise == slug)
            .and_then(|r| r.diagram.clone())
    };
    Ok(Json(serde_json::json!({ "diagram": diagram })))
}

/// (id lớp, người xem có quản lý lớp không). Người ngoài lớp bị chặn.
async fn class_access(
    state: &AppState,
    user: &AuthUser,
    code: &str,
) -> Result<(i64, bool), ApiError> {
    let access = if let Some(db) = &state.db {
        db.check_class_gradebook_viewer(code, user.id, user.role)
            .await
            .map_err(internal)?
    } else {
        let id = read_lock(&state.classes)
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(code))
            .map(|c| c.id);
        match id {
            None => GradebookAccess::NotFound,
            Some(id)
                if user.role.is_admin()
                    || read_lock(&state.class_instructors).get(&id) == Some(&user.id) =>
            {
                GradebookAccess::Instructor(id)
            }
            Some(id) if read_lock(&state.class_members).contains(&(id, user.id)) => {
                GradebookAccess::Member(id)
            }
            Some(_) => GradebookAccess::Forbidden,
        }
    };
    match access {
        GradebookAccess::Instructor(id) => Ok((id, true)),
        GradebookAccess::Member(id) => Ok((id, false)),
        GradebookAccess::NotFound => Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            "Không tìm thấy lớp.",
        )),
        GradebookAccess::Forbidden => Err(api_error(
            StatusCode::FORBIDDEN,
            "CLASS_ACCESS_DENIED",
            "Bạn không thuộc lớp này.",
        )),
    }
}

async fn sets_of(state: &AppState, class_id: i64) -> Result<Vec<PracticeSet>, ApiError> {
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        let rows = client
            .query(
                "SELECT id, title, items FROM practice_sets WHERE class_id=$1 ORDER BY id",
                &[&class_id],
            )
            .await
            .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| PracticeSet {
                id: r.get(0),
                class_id,
                title: r.get(1),
                items: r.get::<_, Pg<Vec<FdItem>>>(2).0,
            })
            .collect())
    } else {
        Ok(read_lock(&state.practice_sets)
            .iter()
            .filter(|s| s.class_id == class_id)
            .cloned()
            .collect())
    }
}

/// Học viên của lớp: (id, tên đăng nhập, họ tên).
async fn students(state: &AppState, class_id: i64) -> Result<Vec<(i64, String, String)>, ApiError> {
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        let rows = client
            .query(
                "SELECT u.id, u.username, u.full_name FROM class_members m
                 JOIN users u ON u.id = m.user_id WHERE m.class_id=$1 ORDER BY u.username",
                &[&class_id],
            )
            .await
            .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| {
                (
                    r.get(0),
                    r.get(1),
                    r.get::<_, Option<String>>(2).unwrap_or_default(),
                )
            })
            .collect())
    } else {
        let users = read_lock(&state.users);
        let mut list: Vec<_> = read_lock(&state.class_members)
            .iter()
            .filter(|(c, _)| *c == class_id)
            .filter_map(|(_, u)| users.get(u))
            .map(|u| (u.id, u.username.clone(), u.full_name.clone()))
            .collect();
        list.sort_by(|a, b| a.1.cmp(&b.1));
        Ok(list)
    }
}

/// Bộ đề của lớp. Học viên thấy đề đã làm đúng của mình; giảng viên thấy thêm thống kê lớp.
pub async fn class_practice(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (class_id, manages) = class_access(&state, &user, &code).await?;
    let sets = sets_of(&state, class_id).await?;
    let mine = solved_by(&state, &[user.id]).await?;
    let done = |solved: &Solved, id: i64, item: &FdItem| {
        solved.contains(&(id, "fd".into(), item.kind.clone(), i64::from(item.seed)))
    };
    let sets_json: Vec<_> = sets
        .iter()
        .map(|s| {
            let items: Vec<_> = s
                .items
                .iter()
                .map(|i| serde_json::json!({ "kind": i.kind, "seed": i.seed, "solved": done(&mine, user.id, i) }))
                .collect();
            serde_json::json!({ "id": s.id, "title": s.title, "items": items })
        })
        .collect();

    let mut stats = Vec::new();
    if manages {
        let list = students(&state, class_id).await?;
        let ids: Vec<i64> = list.iter().map(|s| s.0).collect();
        let solved = solved_by(&state, &ids).await?;
        let mut counts: HashMap<(i64, &str), usize> = HashMap::new();
        for (id, kind, _, _) in &solved {
            *counts.entry((*id, kind.as_str())).or_default() += 1;
        }
        for (id, username, full_name) in list {
            let per_set: Vec<usize> = sets
                .iter()
                .map(|s| s.items.iter().filter(|i| done(&solved, id, i)).count())
                .collect();
            stats.push(serde_json::json!({
                "username": username,
                "full_name": full_name,
                "fd_solved": counts.get(&(id, "fd")).copied().unwrap_or(0),
                "er_solved": counts.get(&(id, "er")).copied().unwrap_or(0),
                "sets": per_set,
            }));
        }
    }
    Ok(Json(
        serde_json::json!({ "can_manage": manages, "sets": sets_json, "students": stats }),
    ))
}

fn require_manager(manages: bool) -> Result<(), ApiError> {
    if manages {
        Ok(())
    } else {
        Err(api_error(
            StatusCode::FORBIDDEN,
            "CLASS_ACCESS_DENIED",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên được sửa bộ đề.",
        ))
    }
}

#[derive(Debug, Deserialize)]
pub struct NewSet {
    pub title: String,
    pub items: Vec<FdItem>,
}

pub async fn create_set(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
    Json(body): Json<NewSet>,
) -> Result<(StatusCode, Json<PracticeSet>), ApiError> {
    let (class_id, manages) = class_access(&state, &user, &code).await?;
    require_manager(manages)?;
    let title = body.title.trim().to_string();
    if title.is_empty() || title.chars().count() > 100 {
        return Err(invalid("Tên bộ đề dài 1–100 ký tự."));
    }
    if body.items.is_empty() || body.items.len() > MAX_SET_ITEMS {
        return Err(invalid("Bộ đề có 1–20 đề."));
    }
    let bad = body.items.iter().any(|i| {
        FdKind::parse(&i.kind)
            .and_then(|k| generate(i.seed, k))
            .is_none()
    });
    if bad {
        return Err(invalid("Có đề không hợp lệ."));
    }
    let id = if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        client
            .query_one(
                "INSERT INTO practice_sets (class_id, title, items) VALUES ($1,$2,$3) RETURNING id",
                &[&class_id, &title, &Pg(&body.items)],
            )
            .await
            .map_err(internal)?
            .get(0)
    } else {
        let mut sets = write_lock(&state.practice_sets);
        let id = sets.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        sets.push(PracticeSet {
            id,
            class_id,
            title: title.clone(),
            items: body.items.clone(),
        });
        id
    };
    Ok((
        StatusCode::CREATED,
        Json(PracticeSet {
            id,
            class_id,
            title,
            items: body.items,
        }),
    ))
}

pub async fn delete_set(
    State(state): State<AppState>,
    user: AuthUser,
    Path((code, id)): Path<(String, i64)>,
) -> Result<StatusCode, ApiError> {
    let (class_id, manages) = class_access(&state, &user, &code).await?;
    require_manager(manages)?;
    if let Some(db) = &state.db {
        let client = db.client().await.map_err(internal)?;
        client
            .execute(
                "DELETE FROM practice_sets WHERE id=$1 AND class_id=$2",
                &[&id, &class_id],
            )
            .await
            .map_err(internal)?;
    } else {
        write_lock(&state.practice_sets).retain(|s| s.id != id || s.class_id != class_id);
    }
    Ok(StatusCode::NO_CONTENT)
}
