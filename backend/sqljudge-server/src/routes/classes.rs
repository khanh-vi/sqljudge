//! Academic classroom management, assignments, late-penalty grading, and CSV gradebook export.

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use fulgor_core::{UserRole, Verdict};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::auth::{AuthUser, SubadminUser};
use crate::db::{
    generate_class_invite_code, score_assignment_problem, ClassAccessResult, ClassActionError,
    GradebookAccess, GradebookClass,
};
use crate::errors::{api_error, ApiError};
use crate::models::{
    AssignmentProblemDto, ClassroomAssignmentDto, ClassroomDto, StudentGradeDto,
    StudentProblemGradeDto,
};
use crate::state::{read_lock, write_lock, AppState};

#[derive(Debug, Deserialize)]
pub struct CreateClassRequest {
    pub code: String,
    pub name: String,
    pub semester: String,
    #[serde(default)]
    pub instructor_username: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateClassRequest {
    pub name: String,
    pub semester: String,
}

#[derive(Debug, Deserialize)]
pub struct JoinClassRequest {
    #[serde(alias = "invite_code")]
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct InviteCodeResponse {
    pub invite_code: String,
}

#[derive(Debug, Serialize)]
pub struct JoinClassResponse {
    pub success: bool,
    pub message: String,
    pub classroom: ClassroomDto,
}

#[derive(Debug, Deserialize)]
pub struct CreateAssignmentRequest {
    pub title: String,
    pub description_md: Option<String>,
    pub deadline: String,
    #[serde(default)]
    pub allow_late: bool,
    #[serde(default)]
    pub late_penalty_pct: i32,
    pub problem_ids: Vec<i64>,
}

fn db_err(message: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", message)
}

fn map_class_action_error(err: ClassActionError) -> ApiError {
    match err {
        ClassActionError::NotFound(msg) => api_error(StatusCode::NOT_FOUND, "CLASS_NOT_FOUND", msg),
        ClassActionError::Forbidden(msg) => api_error(StatusCode::FORBIDDEN, "FORBIDDEN", msg),
        ClassActionError::Conflict(msg) => {
            api_error(StatusCode::CONFLICT, "CLASS_CODE_EXISTS", msg)
        }
        ClassActionError::BadRequest(msg) => {
            api_error(StatusCode::BAD_REQUEST, "INVALID_CLASS_INPUT", msg)
        }
    }
}

/// Escapes a CSV cell and neutralizes spreadsheet formulas (`=`, `+`, `-`, `@`, `\t`, `\r`).
pub(crate) fn csv_escape(val: &str) -> String {
    let trimmed = val.trim_start();
    let neutralized: std::borrow::Cow<'_, str> =
        if trimmed.starts_with(['=', '+', '-', '@']) || val.starts_with(['\t', '\r']) {
            std::borrow::Cow::Owned(format!("'{val}"))
        } else {
            std::borrow::Cow::Borrowed(val)
        };

    if neutralized.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized.into_owned()
    }
}

async fn require_gradebook_instructor(
    state: &AppState,
    target: GradebookClass<'_>,
    user: &AuthUser,
) -> Result<i64, ApiError> {
    if let Some(ref db) = state.db {
        return db
            .check_class_instructor_access(target, user.id, user.role)
            .await
            .map_err(db_err)?
            .map_err(map_class_action_error);
    }

    let classes = read_lock(&state.classes);
    let Some(cls) = classes.iter().find(|c| match target {
        GradebookClass::Code(code) => c.code.eq_ignore_ascii_case(code),
        GradebookClass::Id(id) => c.id == id,
    }) else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{target}'."),
        ));
    };
    let class_id = cls.id;
    drop(classes);

    let instructors = read_lock(&state.class_instructors);
    if !user.role.is_admin() && instructors.get(&class_id) != Some(&user.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xem hoặc xuất bảng điểm lớp này.",
        ));
    }
    Ok(class_id)
}

fn validate_class_name_and_semester(name: &str, semester: &str) -> Result<(), ApiError> {
    if name.is_empty() || name.chars().count() > 255 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_CLASS_NAME",
            "Tên lớp phải từ 1 đến 255 ký tự.",
        ));
    }
    if semester.is_empty() || semester.chars().count() > 30 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_CLASS_SEMESTER",
            "Học kỳ phải từ 1 đến 30 ký tự.",
        ));
    }
    Ok(())
}

fn validate_assignment_payload(
    payload: &CreateAssignmentRequest,
    require_future_deadline: bool,
) -> Result<(String, Option<String>, DateTime<Utc>), ApiError> {
    let title = payload.title.trim().to_string();
    if title.is_empty() || title.chars().count() > 255 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_ASSIGNMENT_INPUT",
            "Tiêu đề bài tập phải từ 1 đến 255 ký tự.",
        ));
    }
    if payload.problem_ids.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_ASSIGNMENT_INPUT",
            "Vui lòng chọn ít nhất 1 đề bài cho bài tập.",
        ));
    }
    if !(0..=100).contains(&payload.late_penalty_pct) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_LATE_PENALTY",
            "Tỷ lệ trừ điểm nộp muộn phải nằm trong khoảng 0 đến 100%.",
        ));
    }
    let deadline = DateTime::parse_from_rfc3339(payload.deadline.trim())
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| {
            api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_DEADLINE",
                "Hạn nộp không đúng định dạng thời gian hợp lệ (RFC3339).",
            )
        })?;
    if require_future_deadline && deadline <= Utc::now() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_DEADLINE",
            "Hạn nộp bài tập phải nằm ở thời điểm trong tương lai.",
        ));
    }
    let desc = payload
        .description_md
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok((title, desc, deadline))
}

fn assignment_submission_cutoff(
    assignment_created_at: Option<&str>,
    member_joined_at: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    let created = assignment_created_at
        .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
        .map(|d| d.with_timezone(&Utc));
    match (created, member_joined_at) {
        (Some(a), Some(j)) => Some(a.max(j)),
        (Some(a), None) => Some(a),
        (None, Some(j)) => Some(j),
        (None, None) => None,
    }
}

fn enrich_in_memory_classroom(
    state: &AppState,
    mut cls: ClassroomDto,
    viewer_id: i64,
    viewer_role: UserRole,
) -> ClassroomDto {
    let subs = read_lock(&state.submissions);
    let members = read_lock(&state.class_members);
    let joined_at_map = read_lock(&state.class_member_joined_at);
    let instructors = read_lock(&state.class_instructors);
    let invite_codes = read_lock(&state.class_invite_codes);
    let can_manage = viewer_role.is_admin() || instructors.get(&cls.id) == Some(&viewer_id);
    cls.is_instructor = can_manage;
    cls.invite_code = if can_manage {
        invite_codes.get(&cls.id).cloned()
    } else {
        None
    };
    let student_count = members.iter().filter(|(cid, _)| *cid == cls.id).count();
    cls.student_count = i32::try_from(student_count).unwrap_or(0);
    let viewer_joined_at = joined_at_map.get(&(cls.id, viewer_id)).copied();

    let mut distinct_pids = HashSet::new();
    for assignment in &mut cls.assignments {
        let deadline = DateTime::parse_from_rfc3339(&assignment.deadline)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        let cutoff =
            assignment_submission_cutoff(assignment.created_at.as_deref(), viewer_joined_at);

        for prob in &mut assignment.problems {
            distinct_pids.insert(prob.problem_id);
            let first_ac = subs
                .iter()
                .filter(|s| {
                    s.user_id == viewer_id
                        && s.problem_id == prob.problem_id
                        && s.verdict == Verdict::Accepted
                        && s.contest_id.is_none()
                        && cutoff.is_none_or(|c| s.created_at >= c)
                })
                .map(|s| s.created_at)
                .min();
            let (_, solved, late_solved) = score_assignment_problem(
                first_ac,
                deadline,
                assignment.allow_late,
                assignment.late_penalty_pct,
                prob.points,
            );
            prob.is_solved = solved;
            prob.is_late_solved = late_solved;
        }
        assignment.problem_count = i32::try_from(assignment.problems.len()).unwrap_or(0);
    }
    cls.problem_count = i32::try_from(distinct_pids.len()).unwrap_or(0);
    cls
}

fn compute_in_memory_grades(
    state: &AppState,
    class_id: i64,
    viewer_filter_user_id: Option<i64>,
) -> Option<Vec<StudentGradeDto>> {
    let classes = read_lock(&state.classes);
    let cls = classes.iter().find(|c| c.id == class_id)?;

    let members = read_lock(&state.class_members);
    let joined_at_map = read_lock(&state.class_member_joined_at);
    let users = read_lock(&state.users);
    let subs = read_lock(&state.submissions);

    let mut assigned_pids = HashSet::new();
    for a in &cls.assignments {
        for p in &a.problems {
            assigned_pids.insert(p.problem_id);
        }
    }
    let total_problems = i32::try_from(assigned_pids.len()).unwrap_or(0);

    let mut member_users: Vec<_> = members
        .iter()
        .filter(|(cid, uid)| {
            *cid == cls.id && viewer_filter_user_id.is_none_or(|target| *uid == target)
        })
        .filter_map(|(_, uid)| users.get(uid).cloned())
        .collect();
    member_users.sort_by(|a, b| {
        let ka = a.student_code.as_deref().unwrap_or(&a.username);
        let kb = b.student_code.as_deref().unwrap_or(&b.username);
        ka.cmp(kb)
    });

    let now = Utc::now();
    let mut out = Vec::with_capacity(member_users.len());
    for user in member_users {
        let member_joined_at = joined_at_map.get(&(cls.id, user.id)).copied();
        let mut best_by_problem: HashMap<i64, (f64, f64, bool)> = HashMap::new();
        let mut best_due_by_problem: HashMap<i64, (f64, f64)> = HashMap::new();
        let mut earliest_cutoff_by_problem: HashMap<i64, Option<DateTime<Utc>>> = HashMap::new();
        let mut problem_details = Vec::new();

        for assignment in &cls.assignments {
            let deadline = DateTime::parse_from_rfc3339(&assignment.deadline)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            let cutoff =
                assignment_submission_cutoff(assignment.created_at.as_deref(), member_joined_at);
            let is_due = deadline <= now;

            for prob in &assignment.problems {
                earliest_cutoff_by_problem
                    .entry(prob.problem_id)
                    .and_modify(|existing| {
                        *existing = match (*existing, cutoff) {
                            (Some(prev), Some(curr)) => Some(prev.min(curr)),
                            _ => None,
                        };
                    })
                    .or_insert(cutoff);

                let first_ac = subs
                    .iter()
                    .filter(|s| {
                        s.user_id == user.id
                            && s.problem_id == prob.problem_id
                            && s.verdict == Verdict::Accepted
                            && s.contest_id.is_none()
                            && cutoff.is_none_or(|c| s.created_at >= c)
                    })
                    .map(|s| s.created_at)
                    .min();
                let (earned, solved, is_late) = score_assignment_problem(
                    first_ac,
                    deadline,
                    assignment.allow_late,
                    assignment.late_penalty_pct,
                    prob.points,
                );
                let status = if solved {
                    if is_late {
                        "late"
                    } else {
                        "solved"
                    }
                } else {
                    "unsolved"
                };
                problem_details.push(StudentProblemGradeDto {
                    assignment_id: assignment.id,
                    assignment_title: assignment.title.clone(),
                    problem_id: prob.problem_id,
                    problem_code: prob.code.clone(),
                    status: status.to_string(),
                    earned_points: (earned * 100.0).round() / 100.0,
                    max_points: prob.points,
                    is_due,
                });

                let max_pts = f64::from(prob.points.max(0));
                let entry = best_by_problem
                    .entry(prob.problem_id)
                    .or_insert((0.0, max_pts, false));
                if earned > entry.0 {
                    entry.0 = earned;
                }
                if max_pts > entry.1 {
                    entry.1 = max_pts;
                }
                if solved {
                    entry.2 = true;
                }

                if is_due {
                    let due_entry = best_due_by_problem
                        .entry(prob.problem_id)
                        .or_insert((0.0, max_pts));
                    if earned > due_entry.0 {
                        due_entry.0 = earned;
                    }
                    if max_pts > due_entry.1 {
                        due_entry.1 = max_pts;
                    }
                }
            }
        }

        let mut earned_sum = 0.0;
        let mut possible_sum = 0.0;
        let mut solved_count = 0i32;
        for (earned, max_pts, solved) in best_by_problem.values() {
            earned_sum += earned;
            possible_sum += max_pts;
            if *solved {
                solved_count += 1;
            }
        }

        let grade_10 = if possible_sum > 0.0 {
            ((earned_sum / possible_sum) * 10.0 * 100.0).round() / 100.0
        } else {
            0.0
        };

        let due_total_problems = i32::try_from(best_due_by_problem.len()).unwrap_or(0);
        let mut due_earned_sum = 0.0;
        let mut due_possible_sum = 0.0;
        for (earned, max_pts) in best_due_by_problem.values() {
            due_earned_sum += earned;
            due_possible_sum += max_pts;
        }
        let due_grade_10 = if due_possible_sum > 0.0 {
            ((due_earned_sum / due_possible_sum) * 10.0 * 100.0).round() / 100.0
        } else {
            0.0
        };

        let matching_subs: Vec<_> = subs
            .iter()
            .filter(|s| {
                s.user_id == user.id
                    && s.contest_id.is_none()
                    && earliest_cutoff_by_problem
                        .get(&s.problem_id)
                        .is_some_and(|cutoff| cutoff.is_none_or(|c| s.created_at >= c))
            })
            .collect();
        let submissions_count = i32::try_from(matching_subs.len()).unwrap_or(0);
        let last_submission_at = matching_subs
            .iter()
            .map(|s| s.created_at)
            .max()
            .map(|t| t.to_rfc3339());

        out.push(StudentGradeDto {
            user_id: user.id,
            username: user.username.clone(),
            student_code: user
                .student_code
                .clone()
                .unwrap_or_else(|| user.username.clone()),
            full_name: user.full_name.clone(),
            class_code: cls.code.clone(),
            solved_problems: solved_count,
            total_problems,
            grade_10,
            due_grade_10,
            due_total_problems,
            submissions_count,
            last_submission_at,
            problem_details,
        });
    }

    Some(out)
}

/// GET /api/v1/classes — list classrooms visible to the authenticated user.
pub async fn list_classes(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<ClassroomDto>>, ApiError> {
    if let Some(ref db) = state.db {
        let classes = db
            .list_classes_for_user(user.id, user.role)
            .await
            .map_err(db_err)?;
        return Ok(Json(classes));
    }

    let classes = read_lock(&state.classes);
    let members = read_lock(&state.class_members);
    let instructors = read_lock(&state.class_instructors);

    let visible: Vec<ClassroomDto> = classes
        .iter()
        .filter(|c| match user.role {
            UserRole::Admin => true,
            UserRole::Subadmin => {
                instructors.get(&c.id) == Some(&user.id) || members.contains(&(c.id, user.id))
            }
            UserRole::Member => members.contains(&(c.id, user.id)),
        })
        .cloned()
        .collect();
    drop(instructors);
    drop(members);
    drop(classes);

    let enriched = visible
        .into_iter()
        .map(|c| enrich_in_memory_classroom(&state, c, user.id, user.role))
        .collect();
    Ok(Json(enriched))
}

/// GET /api/v1/classes/:code — get classroom details & assignments.
pub async fn get_class_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
) -> Result<Json<ClassroomDto>, ApiError> {
    if let Some(ref db) = state.db {
        return match db
            .get_class_detail(&code, user.id, user.role)
            .await
            .map_err(db_err)?
        {
            ClassAccessResult::NotFound => Err(api_error(
                StatusCode::NOT_FOUND,
                "CLASS_NOT_FOUND",
                format!("Không tìm thấy lớp '{code}'."),
            )),
            ClassAccessResult::Forbidden => Err(api_error(
                StatusCode::FORBIDDEN,
                "CLASS_ACCESS_DENIED",
                "Bạn cần tham gia lớp này để xem chi tiết.",
            )),
            ClassAccessResult::Allowed(dto) => Ok(Json(dto)),
        };
    }

    let classes = read_lock(&state.classes);
    let Some(cls) = classes
        .iter()
        .find(|c| c.code.eq_ignore_ascii_case(&code))
        .cloned()
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{code}'."),
        ));
    };
    drop(classes);

    let members = read_lock(&state.class_members);
    let instructors = read_lock(&state.class_instructors);
    let allowed = user.role.is_admin()
        || instructors.get(&cls.id) == Some(&user.id)
        || members.contains(&(cls.id, user.id));
    drop(instructors);
    drop(members);

    if !allowed {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "CLASS_ACCESS_DENIED",
            "Bạn cần tham gia lớp này để xem chi tiết.",
        ));
    }

    Ok(Json(enrich_in_memory_classroom(
        &state, cls, user.id, user.role,
    )))
}

/// POST /api/v1/classes — create a new classroom (Subadmin/Admin only).
pub async fn create_class(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Json(payload): Json<CreateClassRequest>,
) -> Result<(StatusCode, Json<ClassroomDto>), ApiError> {
    let code = payload.code.trim().to_string();
    let name = payload.name.trim().to_string();
    let semester = payload.semester.trim().to_string();

    if code.is_empty()
        || code.chars().count() > 50
        || !code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_CLASS_CODE",
            "Mã lớp phải từ 1 đến 50 ký tự, chỉ gồm chữ cái không dấu, chữ số, dấu '.', '-' hoặc '_'.",
        ));
    }
    validate_class_name_and_semester(&name, &semester)?;

    let requested_instructor = payload
        .instructor_username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(ref db) = state.db {
        let instructor_id = if let Some(uname) = requested_instructor {
            if !subadmin.0.role.is_admin() {
                return Err(api_error(
                    StatusCode::FORBIDDEN,
                    "FORBIDDEN",
                    "Chỉ quản trị viên mới được gán giảng viên khác cho lớp.",
                ));
            }
            db.find_instructor_id_by_username(uname)
                .await
                .map_err(db_err)?
                .ok_or_else(|| {
                    api_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_INSTRUCTOR",
                        format!("Không tìm thấy giảng viên '{uname}' hoặc tài khoản không có quyền giảng viên."),
                    )
                })?
        } else {
            subadmin.0.id
        };

        return match db
            .create_class(&code, &name, &semester, instructor_id)
            .await
            .map_err(db_err)?
        {
            Ok(dto) => Ok((StatusCode::CREATED, Json(dto))),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let instructor_id = if let Some(uname) = requested_instructor {
        if !subadmin.0.role.is_admin() {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Chỉ quản trị viên mới được gán giảng viên khác cho lớp.",
            ));
        }
        let users = read_lock(&state.users);
        users
            .values()
            .find(|u| {
                u.username == uname && (u.role == UserRole::Subadmin || u.role == UserRole::Admin)
            })
            .map(|u| u.id)
            .ok_or_else(|| {
                api_error(
                    StatusCode::BAD_REQUEST,
                    "INVALID_INSTRUCTOR",
                    format!("Không tìm thấy giảng viên '{uname}' hoặc tài khoản không có quyền giảng viên."),
                )
            })?
    } else {
        subadmin.0.id
    };

    let mut classes = write_lock(&state.classes);
    if classes.iter().any(|c| c.code.eq_ignore_ascii_case(&code)) {
        return Err(api_error(
            StatusCode::CONFLICT,
            "CLASS_CODE_EXISTS",
            format!("Mã lớp '{code}' đã tồn tại."),
        ));
    }

    let next_id = classes.iter().map(|c| c.id).max().unwrap_or(100) + 1;
    let instructor_name = {
        let users = read_lock(&state.users);
        users
            .get(&instructor_id)
            .map(|u| u.full_name.clone())
            .unwrap_or_else(|| subadmin.0.username.clone())
    };
    let invite_code = generate_class_invite_code();
    let stored = ClassroomDto {
        id: next_id,
        code,
        name,
        semester,
        instructor_name,
        is_instructor: false,
        invite_code: None,
        student_count: 0,
        problem_count: 0,
        assignments: Vec::new(),
    };
    classes.push(stored.clone());
    drop(classes);

    let mut instructors = write_lock(&state.class_instructors);
    instructors.insert(next_id, instructor_id);
    drop(instructors);

    let mut invite_codes = write_lock(&state.class_invite_codes);
    invite_codes.insert(next_id, invite_code.clone());
    drop(invite_codes);

    let mut dto = stored;
    dto.is_instructor = subadmin.0.role.is_admin() || instructor_id == subadmin.0.id;
    dto.invite_code = Some(invite_code);
    Ok((StatusCode::CREATED, Json(dto)))
}

/// PUT /api/v1/classes/:code — update classroom name and semester (class instructor or Admin only).
pub async fn update_class(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(class_code): Path<String>,
    Json(payload): Json<UpdateClassRequest>,
) -> Result<Json<ClassroomDto>, ApiError> {
    let name = payload.name.trim().to_string();
    let semester = payload.semester.trim().to_string();
    validate_class_name_and_semester(&name, &semester)?;

    if let Some(ref db) = state.db {
        return match db
            .update_class(
                &class_code,
                &name,
                &semester,
                subadmin.0.id,
                subadmin.0.role,
            )
            .await
            .map_err(db_err)?
        {
            Ok(dto) => Ok(Json(dto)),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let mut classes = write_lock(&state.classes);
    let Some(cls) = classes
        .iter_mut()
        .find(|c| c.code.eq_ignore_ascii_case(&class_code))
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        ));
    };

    let instructors = read_lock(&state.class_instructors);
    if !subadmin.0.role.is_admin() && instructors.get(&cls.id) != Some(&subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được chỉnh sửa lớp này.",
        ));
    }
    drop(instructors);

    cls.name = name;
    cls.semester = semester;
    let updated = cls.clone();
    drop(classes);

    Ok(Json(enrich_in_memory_classroom(
        &state,
        updated,
        subadmin.0.id,
        subadmin.0.role,
    )))
}

/// DELETE /api/v1/classes/:code — archive/delete a classroom (class instructor or Admin only).
pub async fn delete_class(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(class_code): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if let Some(ref db) = state.db {
        return match db
            .archive_class(&class_code, subadmin.0.id, subadmin.0.role)
            .await
            .map_err(db_err)?
        {
            Ok(()) => Ok(Json(serde_json::json!({
                "success": true,
                "message": format!("Đã xoá lớp '{class_code}'.")
            }))),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let mut classes = write_lock(&state.classes);
    let Some(pos) = classes
        .iter()
        .position(|c| c.code.eq_ignore_ascii_case(&class_code))
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        ));
    };
    let class_id = classes[pos].id;

    let instructors = read_lock(&state.class_instructors);
    if !subadmin.0.role.is_admin() && instructors.get(&class_id) != Some(&subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xoá lớp này.",
        ));
    }
    drop(instructors);

    classes.remove(pos);
    drop(classes);
    write_lock(&state.class_members).retain(|(cid, _)| *cid != class_id);
    write_lock(&state.class_member_joined_at).retain(|(cid, _), _| *cid != class_id);
    write_lock(&state.class_instructors).remove(&class_id);
    write_lock(&state.class_invite_codes).remove(&class_id);

    Ok(Json(serde_json::json!({
        "success": true,
        "message": format!("Đã xoá lớp '{class_code}'.")
    })))
}

/// POST /api/v1/classes/:code/invite-code/regenerate — rotate the class invite code (instructor or Admin only).
pub async fn regenerate_invite_code(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(class_code): Path<String>,
) -> Result<Json<InviteCodeResponse>, ApiError> {
    if let Some(ref db) = state.db {
        return match db
            .regenerate_class_invite_code(&class_code, subadmin.0.id, subadmin.0.role)
            .await
            .map_err(db_err)?
        {
            Ok(invite_code) => Ok(Json(InviteCodeResponse { invite_code })),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let class_id = {
        let classes = read_lock(&state.classes);
        classes
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(&class_code))
            .map(|c| c.id)
    }
    .ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        )
    })?;

    let instructors = read_lock(&state.class_instructors);
    if !subadmin.0.role.is_admin() && instructors.get(&class_id) != Some(&subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được đổi mã mời.",
        ));
    }
    drop(instructors);

    let new_code = generate_class_invite_code();
    let mut invite_codes = write_lock(&state.class_invite_codes);
    invite_codes.insert(class_id, new_code.clone());
    Ok(Json(InviteCodeResponse {
        invite_code: new_code,
    }))
}

/// POST /api/v1/classes/join — enroll the authenticated user into a class by invite code (#75).
pub async fn join_class(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<JoinClassRequest>,
) -> Result<Json<JoinClassResponse>, ApiError> {
    let invite_code = payload.code.trim();
    if invite_code.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_INVITE_CODE",
            "Vui lòng nhập mã mời vào lớp.",
        ));
    }

    if let Some(ref db) = state.db {
        let cls = db
            .join_class_by_invite_code(invite_code, user.id, user.role)
            .await
            .map_err(db_err)?
            .ok_or_else(|| {
                api_error(
                    StatusCode::NOT_FOUND,
                    "CLASS_NOT_FOUND",
                    "Mã mời lớp học không hợp lệ hoặc không tồn tại.",
                )
            })?;
        return Ok(Json(JoinClassResponse {
            success: true,
            message: format!("Đã tham gia lớp '{}'.", cls.name),
            classroom: cls,
        }));
    }

    let matched_class_id = {
        let invite_codes = read_lock(&state.class_invite_codes);
        invite_codes
            .iter()
            .find(|(_, code)| code.eq_ignore_ascii_case(invite_code))
            .map(|(cid, _)| *cid)
    };
    let cls = matched_class_id
        .and_then(|cid| {
            let classes = read_lock(&state.classes);
            classes.iter().find(|c| c.id == cid).cloned()
        })
        .ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "CLASS_NOT_FOUND",
                "Mã mời lớp học không hợp lệ hoặc không tồn tại.",
            )
        })?;

    {
        let mut members = write_lock(&state.class_members);
        members.insert((cls.id, user.id));
    }
    {
        let mut joined_at = write_lock(&state.class_member_joined_at);
        joined_at.entry((cls.id, user.id)).or_insert_with(Utc::now);
    }

    let enriched = enrich_in_memory_classroom(&state, cls, user.id, user.role);
    Ok(Json(JoinClassResponse {
        success: true,
        message: format!("Đã tham gia lớp '{}'.", enriched.name),
        classroom: enriched,
    }))
}

/// POST /api/v1/classes/:code/assignments — create a class assignment with deadline & late policy.
pub async fn create_assignment(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(class_code): Path<String>,
    Json(payload): Json<CreateAssignmentRequest>,
) -> Result<(StatusCode, Json<ClassroomAssignmentDto>), ApiError> {
    let (title, desc, deadline) = validate_assignment_payload(&payload, true)?;

    if let Some(ref db) = state.db {
        return match db
            .create_class_assignment(
                &class_code,
                subadmin.0.id,
                subadmin.0.role,
                &title,
                desc.as_deref(),
                deadline,
                payload.allow_late,
                payload.late_penalty_pct,
                &payload.problem_ids,
            )
            .await
            .map_err(db_err)?
        {
            Ok(dto) => Ok((StatusCode::CREATED, Json(dto))),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let mut classes = write_lock(&state.classes);
    let Some(cls) = classes
        .iter_mut()
        .find(|c| c.code.eq_ignore_ascii_case(&class_code))
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        ));
    };

    let instructors = read_lock(&state.class_instructors);
    if !subadmin.0.role.is_admin() && instructors.get(&cls.id) != Some(&subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được giao bài tập.",
        ));
    }
    drop(instructors);

    let problems_map = read_lock(&state.problems);
    let mut attached = Vec::new();
    let mut seen = HashSet::new();
    for pid in &payload.problem_ids {
        if !seen.insert(*pid) {
            continue;
        }
        let Some(p) = problems_map.values().find(|rec| {
            rec.id == *pid
                && (rec.is_visible
                    || subadmin.0.role.is_admin()
                    || rec.created_by == Some(subadmin.0.id))
        }) else {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "PROBLEM_NOT_FOUND",
                format!("Đề bài ID {pid} không tồn tại hoặc là đề nháp của giảng viên khác."),
            ));
        };
        attached.push(AssignmentProblemDto {
            problem_id: p.id,
            code: p.code.clone(),
            slug: p.slug.clone(),
            title: p.title.clone(),
            difficulty: p.difficulty.clone(),
            points: 100,
            is_solved: false,
            is_late_solved: false,
        });
    }
    drop(problems_map);

    let next_aid = cls
        .assignments
        .iter()
        .map(|a| a.id)
        .max()
        .unwrap_or(cls.id * 10)
        + 1;
    let dto = ClassroomAssignmentDto {
        id: next_aid,
        title,
        description_md: desc,
        created_at: Some(Utc::now().to_rfc3339()),
        deadline: deadline.to_rfc3339(),
        problem_count: i32::try_from(attached.len()).unwrap_or(0),
        allow_late: payload.allow_late,
        late_penalty_pct: if payload.allow_late {
            payload.late_penalty_pct
        } else {
            0
        },
        problems: attached,
    };
    cls.assignments.push(dto.clone());
    Ok((StatusCode::CREATED, Json(dto)))
}

/// PUT /api/v1/classes/:code/assignments/:assignment_id — update an assignment (instructor or Admin only).
pub async fn update_assignment(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path((class_code, assignment_id)): Path<(String, i64)>,
    Json(payload): Json<CreateAssignmentRequest>,
) -> Result<Json<ClassroomAssignmentDto>, ApiError> {
    let (title, desc, deadline) = validate_assignment_payload(&payload, false)?;

    if let Some(ref db) = state.db {
        return match db
            .update_class_assignment(
                &class_code,
                assignment_id,
                subadmin.0.id,
                subadmin.0.role,
                &title,
                desc.as_deref(),
                deadline,
                payload.allow_late,
                payload.late_penalty_pct,
                &payload.problem_ids,
            )
            .await
            .map_err(db_err)?
        {
            Ok(dto) => Ok(Json(dto)),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let mut classes = write_lock(&state.classes);
    let Some(cls) = classes
        .iter_mut()
        .find(|c| c.code.eq_ignore_ascii_case(&class_code))
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        ));
    };

    let instructors = read_lock(&state.class_instructors);
    if !subadmin.0.role.is_admin() && instructors.get(&cls.id) != Some(&subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được sửa bài tập.",
        ));
    }
    drop(instructors);

    let Some(existing_assignment) = cls.assignments.iter_mut().find(|a| a.id == assignment_id)
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "ASSIGNMENT_NOT_FOUND",
            format!("Không tìm thấy bài tập #{assignment_id} trong lớp '{class_code}'."),
        ));
    };

    let current_deadline = DateTime::parse_from_rfc3339(&existing_assignment.deadline)
        .map(|d| d.with_timezone(&Utc))
        .ok();
    if current_deadline != Some(deadline) && deadline <= Utc::now() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_DEADLINE",
            "Hạn nộp mới của bài tập phải nằm ở thời điểm trong tương lai.",
        ));
    }

    let problems_map = read_lock(&state.problems);
    let mut attached = Vec::new();
    let mut seen = HashSet::new();
    for pid in &payload.problem_ids {
        if !seen.insert(*pid) {
            continue;
        }
        let Some(p) = problems_map.values().find(|rec| {
            rec.id == *pid
                && (rec.is_visible
                    || subadmin.0.role.is_admin()
                    || rec.created_by == Some(subadmin.0.id)
                    || existing_assignment
                        .problems
                        .iter()
                        .any(|a| a.problem_id == rec.id))
        }) else {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "PROBLEM_NOT_FOUND",
                format!("Đề bài ID {pid} không tồn tại hoặc là đề nháp của giảng viên khác."),
            ));
        };
        attached.push(AssignmentProblemDto {
            problem_id: p.id,
            code: p.code.clone(),
            slug: p.slug.clone(),
            title: p.title.clone(),
            difficulty: p.difficulty.clone(),
            points: 100,
            is_solved: false,
            is_late_solved: false,
        });
    }
    drop(problems_map);

    existing_assignment.title = title;
    existing_assignment.description_md = desc;
    existing_assignment.deadline = deadline.to_rfc3339();
    existing_assignment.allow_late = payload.allow_late;
    existing_assignment.late_penalty_pct = if payload.allow_late {
        payload.late_penalty_pct
    } else {
        0
    };
    existing_assignment.problem_count = i32::try_from(attached.len()).unwrap_or(0);
    existing_assignment.problems = attached;

    Ok(Json(existing_assignment.clone()))
}

/// DELETE /api/v1/classes/:code/assignments/:assignment_id — delete an assignment (instructor or Admin only).
pub async fn delete_assignment(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path((class_code, assignment_id)): Path<(String, i64)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if let Some(ref db) = state.db {
        return match db
            .delete_class_assignment(&class_code, assignment_id, subadmin.0.id, subadmin.0.role)
            .await
            .map_err(db_err)?
        {
            Ok(()) => Ok(Json(serde_json::json!({
                "success": true,
                "message": "Đã xoá bài tập khỏi lớp."
            }))),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let mut classes = write_lock(&state.classes);
    let Some(cls) = classes
        .iter_mut()
        .find(|c| c.code.eq_ignore_ascii_case(&class_code))
    else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        ));
    };

    let instructors = read_lock(&state.class_instructors);
    if !subadmin.0.role.is_admin() && instructors.get(&cls.id) != Some(&subadmin.0.id) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xoá bài tập.",
        ));
    }
    drop(instructors);

    let before = cls.assignments.len();
    cls.assignments.retain(|a| a.id != assignment_id);
    if cls.assignments.len() == before {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "ASSIGNMENT_NOT_FOUND",
            format!("Không tìm thấy bài tập #{assignment_id} trong lớp '{class_code}'."),
        ));
    }
    Ok(Json(serde_json::json!({
        "success": true,
        "message": "Đã xoá bài tập khỏi lớp."
    })))
}

/// DELETE /api/v1/classes/:code/members/:member_id — remove a member (instructor/Admin) or leave class (`me` / self) (#88).
pub async fn remove_class_member(
    State(state): State<AppState>,
    user: AuthUser,
    Path((class_code, member_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let target_user_id = if member_id.eq_ignore_ascii_case("me") {
        user.id
    } else {
        member_id.parse::<i64>().map_err(|_| {
            api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_MEMBER_ID",
                "Mã thành viên không hợp lệ.",
            )
        })?
    };

    if let Some(ref db) = state.db {
        return match db
            .remove_class_member(&class_code, target_user_id, user.id, user.role)
            .await
            .map_err(db_err)?
        {
            Ok(()) => Ok(Json(serde_json::json!({
                "success": true,
                "message": if target_user_id == user.id {
                    "Đã rời khỏi lớp học."
                } else {
                    "Đã xoá thành viên khỏi lớp học."
                }
            }))),
            Err(err) => Err(map_class_action_error(err)),
        };
    }

    let class_id = {
        let classes = read_lock(&state.classes);
        classes
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(&class_code))
            .map(|c| c.id)
    }
    .ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        )
    })?;

    let instructors = read_lock(&state.class_instructors);
    let can_manage = user.role.is_admin() || instructors.get(&class_id) == Some(&user.id);
    drop(instructors);

    if !can_manage && target_user_id != user.id {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xoá thành viên khác.",
        ));
    }

    let removed = {
        let mut members = write_lock(&state.class_members);
        members.remove(&(class_id, target_user_id))
    };
    if !removed {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "MEMBER_NOT_FOUND",
            "Thành viên này không có trong lớp học.",
        ));
    }
    write_lock(&state.class_member_joined_at).remove(&(class_id, target_user_id));

    Ok(Json(serde_json::json!({
        "success": true,
        "message": if target_user_id == user.id {
            "Đã rời khỏi lớp học."
        } else {
            "Đã xoá thành viên khỏi lớp học."
        }
    })))
}

/// GET /api/v1/classes/:code/grades — class gradebook (class instructor/Admin sees all; enrolled member sees own row) (#88).
pub async fn get_class_grades(
    State(state): State<AppState>,
    user: AuthUser,
    Path(class_code): Path<String>,
) -> Result<Json<Vec<StudentGradeDto>>, ApiError> {
    if let Some(ref db) = state.db {
        let (class_id, viewer_filter) = match db
            .check_class_gradebook_viewer(&class_code, user.id, user.role)
            .await
            .map_err(db_err)?
        {
            GradebookAccess::NotFound => {
                return Err(api_error(
                    StatusCode::NOT_FOUND,
                    "CLASS_NOT_FOUND",
                    format!("Không tìm thấy lớp '{class_code}'."),
                ));
            }
            GradebookAccess::Forbidden => {
                return Err(api_error(
                    StatusCode::FORBIDDEN,
                    "CLASS_ACCESS_DENIED",
                    "Bạn cần tham gia lớp này hoặc là giảng viên phụ trách để xem bảng điểm.",
                ));
            }
            GradebookAccess::Instructor(id) => (id, None),
            GradebookAccess::Member(id) => (id, Some(user.id)),
        };

        let grades = db
            .get_class_grades(class_id, viewer_filter)
            .await
            .map_err(db_err)?
            .ok_or_else(|| {
                api_error(
                    StatusCode::NOT_FOUND,
                    "CLASS_NOT_FOUND",
                    format!("Không tìm thấy lớp '{class_code}'."),
                )
            })?;
        return Ok(Json(grades));
    }

    let class_id = {
        let classes = read_lock(&state.classes);
        classes
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(&class_code))
            .map(|c| c.id)
    }
    .ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        )
    })?;

    let can_manage = {
        let instructors = read_lock(&state.class_instructors);
        user.role.is_admin() || instructors.get(&class_id) == Some(&user.id)
    };
    let viewer_filter = if can_manage {
        None
    } else {
        let members = read_lock(&state.class_members);
        if !members.contains(&(class_id, user.id)) {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "CLASS_ACCESS_DENIED",
                "Bạn cần tham gia lớp này hoặc là giảng viên phụ trách để xem bảng điểm.",
            ));
        }
        Some(user.id)
    };

    let grades = compute_in_memory_grades(&state, class_id, viewer_filter).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_code}'."),
        )
    })?;
    Ok(Json(grades))
}

/// GET /api/v1/subadmin/classes/:id/gradebook/export — UTF-8 BOM CSV export from real grades.
pub async fn export_class_gradebook(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(class_id): Path<i64>,
) -> Result<Response, ApiError> {
    let class_id =
        require_gradebook_instructor(&state, GradebookClass::Id(class_id), &subadmin.0).await?;

    let grades = if let Some(db) = &state.db {
        db.get_class_grades(class_id, None).await.map_err(db_err)?
    } else {
        compute_in_memory_grades(&state, class_id, None)
    }
    .ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            "CLASS_NOT_FOUND",
            format!("Không tìm thấy lớp '{class_id}'."),
        )
    })?;

    let detail_columns: Vec<(i64, i64, String)> = grades
        .first()
        .map(|g| {
            g.problem_details
                .iter()
                .map(|d| {
                    (
                        d.assignment_id,
                        d.problem_id,
                        format!("{} - {}", d.assignment_title, d.problem_code),
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    let mut csv_data = String::new();
    csv_data.push('\u{FEFF}');
    csv_data.push_str(
        "STT,MSSV,Ho_Va_Ten,Lop_Hoc_Phan,So_Bai_Giai,Tong_So_Bai,Diem_He_10,Diem_Da_Den_Han,So_Lan_Nop",
    );
    for (_, _, col_label) in &detail_columns {
        csv_data.push(',');
        csv_data.push_str(&csv_escape(col_label));
    }
    csv_data.push_str("\r\n");

    for (idx, g) in grades.iter().enumerate() {
        let due_col = if g.due_total_problems > 0 {
            format!("{:.2}", g.due_grade_10)
        } else {
            String::new()
        };
        csv_data.push_str(&format!(
            "{},{},{},{},{},{},{:.2},{},{}",
            idx + 1,
            csv_escape(&g.student_code),
            csv_escape(&g.full_name),
            csv_escape(&g.class_code),
            g.solved_problems,
            g.total_problems,
            g.grade_10,
            due_col,
            g.submissions_count
        ));
        for (aid, pid, _) in &detail_columns {
            let status_label = g
                .problem_details
                .iter()
                .find(|d| d.assignment_id == *aid && d.problem_id == *pid)
                .map(|d| match d.status.as_str() {
                    "solved" => "Dung han",
                    "late" => "Nop muon",
                    _ => "Chua giai",
                })
                .unwrap_or("Chua giai");
            csv_data.push(',');
            csv_data.push_str(status_label);
        }
        csv_data.push_str("\r\n");
    }

    let fallback_label = class_id.to_string();
    let safe_label: String = grades
        .first()
        .map(|g| g.class_code.as_str())
        .unwrap_or(&fallback_label)
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let filename = format!("attachment; filename=\"BangDiem_Lop_{safe_label}_MSSV.csv\"");

    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, &filename),
        ],
        csv_data,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::csv_escape;

    #[test]
    fn csv_escape_neutralizes_formula_prefixes() {
        assert_eq!(csv_escape("Nguyen Van A"), "Nguyen Van A");
        assert_eq!(csv_escape("=SUM(A1:A2)"), "'=SUM(A1:A2)");
        assert_eq!(csv_escape("+84123456"), "'+84123456");
        assert_eq!(csv_escape("-1+1"), "'-1+1");
        assert_eq!(csv_escape("@cmd"), "'@cmd");
        assert_eq!(csv_escape(" =1+1"), "' =1+1");
        assert_eq!(csv_escape("=SUM(1,2)"), "\"'=SUM(1,2)\"");
    }
}
