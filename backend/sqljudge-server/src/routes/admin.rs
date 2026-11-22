//! Administrator console endpoints: user role management, promotions, and sandbox control.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use fulgor_core::UserRole;
use fulgor_judge::sandbox::network::check_mssql_connection;
use serde::{Deserialize, Serialize};

use crate::auth::AdminUser;
use crate::models::RoleAuditLog;
use crate::routes::auth::UserDto;
use crate::state::{read_lock, write_lock, AppState};

#[derive(Debug, Deserialize)]
pub struct ListUsersQuery {
    pub search: Option<String>,
    pub role: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ListUsersResponse {
    pub users: Vec<UserDto>,
    pub total: usize,
}

/// GET /api/v1/admin/users — lists registered platform users.
pub async fn list_users(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(params): Query<ListUsersQuery>,
) -> Result<Json<ListUsersResponse>, (StatusCode, Json<serde_json::Value>)> {
    if let Some(ref db) = state.db {
        let records = db
            .list_users(params.search.as_deref(), params.role.as_deref())
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?;
        let users: Vec<UserDto> = records.iter().map(UserDto::from).collect();
        let total = users.len();
        return Ok(Json(ListUsersResponse { users, total }));
    }

    let users = read_lock(&state.users);
    let mut list: Vec<UserDto> = users
        .values()
        .filter(|u| {
            if let Some(role_filter) = &params.role {
                if !u.role.as_str().eq_ignore_ascii_case(role_filter) {
                    return false;
                }
            }
            if let Some(search) = &params.search {
                let term = search.to_ascii_lowercase();
                return u.username.to_ascii_lowercase().contains(&term)
                    || u.full_name.to_ascii_lowercase().contains(&term)
                    || u.email.to_ascii_lowercase().contains(&term);
            }
            true
        })
        .map(UserDto::from)
        .collect();

    list.sort_by_key(|u| u.id);
    let total = list.len();

    Ok(Json(ListUsersResponse { users: list, total }))
}

#[derive(Debug, Deserialize)]
pub struct UpdateRoleRequest {
    pub new_role: UserRole,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UpdateRoleResponse {
    pub success: bool,
    pub user_id: i64,
    pub previous_role: UserRole,
    pub new_role: UserRole,
    pub updated_at: String,
}

/// PATCH /api/v1/admin/users/:id/role — promotes/demotes a user and records an audit log.
pub async fn update_user_role(
    State(state): State<AppState>,
    admin: AdminUser,
    Path(target_id): Path<i64>,
    Json(payload): Json<UpdateRoleRequest>,
) -> Result<Json<UpdateRoleResponse>, (StatusCode, Json<serde_json::Value>)> {
    let now = Utc::now();

    if let Some(ref db) = state.db {
        let updated = db
            .update_user_role(
                target_id,
                admin.0.id,
                payload.new_role,
                payload.reason.as_deref(),
            )
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?
            .ok_or_else(|| {
                (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({
                        "error_code": "USER_NOT_FOUND",
                        "message": format!("Target user ID {target_id} not found.")
                    })),
                )
            })?;

        return Ok(Json(UpdateRoleResponse {
            success: true,
            user_id: target_id,
            previous_role: updated.0,
            new_role: updated.1,
            updated_at: now.to_rfc3339(),
        }));
    }

    let mut users = write_lock(&state.users);
    let user = users.get_mut(&target_id).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "USER_NOT_FOUND",
                "message": format!("Target user ID {target_id} not found.")
            })),
        )
    })?;

    let old_role = user.role;
    user.role = payload.new_role;
    user.promoted_by = Some(admin.0.id);
    user.promoted_at = Some(now);
    user.updated_at = now;

    // Record immutable audit log
    let mut audit_logs = write_lock(&state.audit_logs);
    let audit_id = (audit_logs.len() as i64) + 1;
    audit_logs.push(RoleAuditLog {
        id: audit_id,
        target_user_id: target_id,
        actor_admin_id: admin.0.id,
        old_role,
        new_role: payload.new_role,
        reason: payload.reason,
        created_at: now,
    });

    Ok(Json(UpdateRoleResponse {
        success: true,
        user_id: target_id,
        previous_role: old_role,
        new_role: payload.new_role,
        updated_at: now.to_rfc3339(),
    }))
}

/// GET /api/v1/admin/audit-logs — returns audit log trail for role modifications.
pub async fn list_audit_logs(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<RoleAuditLog>>, (StatusCode, Json<serde_json::Value>)> {
    if let Some(ref db) = state.db {
        let logs = db.list_audit_logs().await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
        return Ok(Json(logs));
    }

    let logs = read_lock(&state.audit_logs);
    Ok(Json(logs.clone()))
}

#[derive(Debug, Serialize)]
pub struct SandboxHealthResponse {
    pub status: String,
    pub active_nodes: usize,
    pub total_supported_nodes: usize,
    pub default_engine: String,
    pub sqlite_status: String,
    pub mssql_status: String,
    pub postgres_status: String,
    pub mssql_pool: Option<fulgor_judge::MssqlPoolState>,
    pub sandbox_queue: crate::sandbox_gate::GateSnapshot,
}

/// POST /api/v1/admin/sandboxes — checks all configured database sandbox connections.
pub async fn check_sandboxes(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Json<SandboxHealthResponse> {
    let mut active_nodes = 1; // SQLite in-memory is always active

    let mssql_status = match &state.endpoints.mssql {
        Some(endpoint) => match check_mssql_connection(&endpoint.connection_string).await {
            Ok(()) => {
                active_nodes += 1;
                "connected".to_string()
            }
            Err(_) => "connection_failed".to_string(),
        },
        None => "not_configured".to_string(),
    };

    let postgres_status = match &state.endpoints.pg {
        Some(pg) => match pg.probe().await {
            Ok(()) => {
                active_nodes += 1;
                "connected".to_string()
            }
            Err(_) => "connection_failed".to_string(),
        },
        None => "not_configured".to_string(),
    };

    let status = if active_nodes >= 3 {
        "healthy".to_string()
    } else {
        "degraded".to_string()
    };

    let mssql_pool = state
        .endpoints
        .mssql
        .as_ref()
        .and_then(|e| e.pool.as_ref())
        .map(fulgor_judge::MssqlPool::state);
    let sandbox_queue = state.sandbox_gate.snapshot();

    Json(SandboxHealthResponse {
        status,
        active_nodes,
        total_supported_nodes: 3,
        default_engine: "sqlite-memory-authorizer".to_string(),
        sqlite_status: "connected".to_string(),
        mssql_status,
        postgres_status,
        mssql_pool,
        sandbox_queue,
    })
}
