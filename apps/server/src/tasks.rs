//! Task endpoints for a project.
//!
//! Tasks are the second stage of the TeamSpace workflow
//! (`Project -> Tasks -> Discussion -> ...`). Every handler is behind
//! [`AuthUser`] and every task operation is scoped to one project.
//!
//! Access rules:
//!
//! - the owner and any member may read, create and update tasks;
//! - only the owner may delete a task;
//! - a user with no access to the project gets `404`, exactly like a missing
//!   project, so identifiers do not leak existence. A member attempting an
//!   owner-only action gets `403`, because they already know the project exists.
//!
//! An assignee must be a participant of the project (its owner or one of its
//! members). That rule is enforced inside the same statement as the write, so a
//! member removed concurrently cannot leave a task assigned to a non-participant.

use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};

use crate::auth::AuthUser;
use crate::errors::{forbidden, internal_error, invalid_request, log_database_error, not_found};
use crate::projects::{
    Project, deserialize_optional_field, parse_project_id, require_accessible_project,
};

/// Largest task title accepted, matching `tasks.title VARCHAR(200)`.
pub const MAX_TASK_TITLE_LENGTH: usize = 200;

/// Largest description accepted, matching the `tasks_description_length` check.
pub const MAX_TASK_DESCRIPTION_LENGTH: usize = 2000;

/// The three task states supported by this milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
}

impl TaskStatus {
    /// The value stored in `tasks.status`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }

    /// Parses a client-supplied status. The comparison is exact: statuses are a
    /// closed, machine-readable set, not free text.
    fn parse(value: &str) -> Result<Self, ValidationError> {
        match value {
            "todo" => Ok(Self::Todo),
            "in_progress" => Ok(Self::InProgress),
            "done" => Ok(Self::Done),
            _ => Err(ValidationError::InvalidStatus),
        }
    }
}

/// A task row as stored in PostgreSQL.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Task {
    pub id: i64,
    pub project_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub assignee_id: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Response of `GET /projects/{project_id}/tasks`.
#[derive(Debug, Serialize)]
pub struct ListTasksResponse {
    pub tasks: Vec<Task>,
}

/// Response of `DELETE /projects/{project_id}/tasks/{task_id}`.
#[derive(Debug, Serialize)]
pub struct DeleteTaskResponse {
    pub status: &'static str,
}

/// Body of `POST /projects/{project_id}/tasks`.
#[derive(Debug, Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub assignee_id: Option<i64>,
}

/// Body of `PATCH /projects/{project_id}/tasks/{task_id}`.
///
/// Every field is optional. `description: null` clears the description and
/// `assignee_id: null` unassigns the task, while omitting either leaves the
/// stored value unchanged.
#[derive(Debug, Deserialize)]
pub struct UpdateTaskRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_field")]
    pub description: Option<Option<String>>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_field")]
    pub assignee_id: Option<Option<i64>>,
}

/// A create request that passed validation.
#[derive(Debug)]
struct ValidTask {
    title: String,
    description: Option<String>,
    assignee_id: Option<i64>,
}

/// An update request that passed validation.
#[derive(Debug)]
struct ValidTaskUpdate {
    title: Option<String>,
    /// `Some(None)` clears the description, `None` leaves it unchanged.
    description: Option<Option<String>>,
    status: Option<TaskStatus>,
    /// `Some(None)` unassigns the task, `None` leaves it unchanged.
    assignee_id: Option<Option<i64>>,
}

/// Reason a task request is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValidationError {
    TitleEmpty,
    TitleTooLong,
    DescriptionTooLong,
    InvalidStatus,
    InvalidAssignee,
    EmptyUpdate,
}

impl ValidationError {
    fn message(self) -> &'static str {
        match self {
            Self::TitleEmpty => "title must not be empty",
            Self::TitleTooLong => "title must be at most 200 characters",
            Self::DescriptionTooLong => "description must be at most 2000 characters",
            Self::InvalidStatus => "status must be one of todo, in_progress or done",
            Self::InvalidAssignee => "assignee_id must be a positive user id",
            Self::EmptyUpdate => {
                "provide at least one of title, description, status or assignee_id"
            }
        }
    }
}

/// Trims and validates a task title.
fn validate_title(title: &str) -> Result<String, ValidationError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(ValidationError::TitleEmpty);
    }
    if title.chars().count() > MAX_TASK_TITLE_LENGTH {
        return Err(ValidationError::TitleTooLong);
    }

    Ok(title.to_owned())
}

/// Trims a description, mapping blank input to "no description".
fn normalize_description(description: Option<String>) -> Result<Option<String>, ValidationError> {
    let Some(description) = description else {
        return Ok(None);
    };

    let description = description.trim();
    if description.chars().count() > MAX_TASK_DESCRIPTION_LENGTH {
        return Err(ValidationError::DescriptionTooLong);
    }
    if description.is_empty() {
        return Ok(None);
    }

    Ok(Some(description.to_owned()))
}

/// Rejects ids that cannot exist, so a bad value never reaches the database.
fn normalize_assignee(assignee_id: Option<i64>) -> Result<Option<i64>, ValidationError> {
    match assignee_id {
        Some(assignee_id) if assignee_id > 0 => Ok(Some(assignee_id)),
        Some(_) => Err(ValidationError::InvalidAssignee),
        None => Ok(None),
    }
}

impl CreateTaskRequest {
    fn validate(self) -> Result<ValidTask, ValidationError> {
        Ok(ValidTask {
            title: validate_title(&self.title)?,
            description: normalize_description(self.description)?,
            assignee_id: normalize_assignee(self.assignee_id)?,
        })
    }
}

impl UpdateTaskRequest {
    fn validate(self) -> Result<ValidTaskUpdate, ValidationError> {
        let title = self.title.as_deref().map(validate_title).transpose()?;
        let description = match self.description {
            Some(description) => Some(normalize_description(description)?),
            None => None,
        };
        let status = match self.status.as_deref() {
            Some(status) => Some(TaskStatus::parse(status)?),
            None => None,
        };
        let assignee_id = match self.assignee_id {
            Some(assignee_id) => Some(normalize_assignee(assignee_id)?),
            None => None,
        };

        if title.is_none() && description.is_none() && status.is_none() && assignee_id.is_none() {
            return Err(ValidationError::EmptyUpdate);
        }

        Ok(ValidTaskUpdate {
            title,
            description,
            status,
            assignee_id,
        })
    }
}

/// The error returned for any task the caller cannot see.
fn task_not_found() -> Response {
    not_found("task not found")
}

fn invalid_assignee() -> Response {
    invalid_request("assignee must be a member of this project")
}

/// Parses both path ids, treating a malformed or non-positive id as not found.
fn parse_task_path(path: Result<Path<(i64, i64)>, PathRejection>) -> Result<(i64, i64), Response> {
    match path {
        Ok(Path((project_id, task_id))) if project_id > 0 && task_id > 0 => {
            Ok((project_id, task_id))
        }
        _ => Err(task_not_found()),
    }
}

/// Tasks are deleted by the project owner only.
fn require_owner(project: &Project, user_id: i64) -> Result<(), Response> {
    if project.owner_id == user_id {
        Ok(())
    } else {
        Err(forbidden("only the project owner can delete tasks"))
    }
}

async fn list_tasks_for_project(pool: &PgPool, project_id: i64) -> Result<Vec<Task>, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        r#"
        SELECT id, project_id, title, description, status, assignee_id, created_at, updated_at
        FROM tasks
        WHERE project_id = $1
        ORDER BY created_at DESC, id DESC
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await
}

async fn find_task(
    pool: &PgPool,
    project_id: i64,
    task_id: i64,
) -> Result<Option<Task>, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        r#"
        SELECT id, project_id, title, description, status, assignee_id, created_at, updated_at
        FROM tasks
        WHERE id = $1
          AND project_id = $2
        "#,
    )
    .bind(task_id)
    .bind(project_id)
    .fetch_optional(pool)
    .await
}

async fn task_exists(pool: &PgPool, project_id: i64, task_id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM tasks WHERE id = $1 AND project_id = $2)",
    )
    .bind(task_id)
    .bind(project_id)
    .fetch_one(pool)
    .await
}

/// Inserts a task when the assignee, if any, belongs to the project.
///
/// The participant check lives in the same statement as the insert so the two
/// cannot disagree if a membership changes concurrently. `Ok(None)` means the
/// assignee is not a participant.
async fn insert_task(
    pool: &PgPool,
    project_id: i64,
    task: &ValidTask,
) -> Result<Option<Task>, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        r#"
        INSERT INTO tasks (project_id, title, description, assignee_id)
        SELECT $1, $2, $3, $4
        WHERE $4::bigint IS NULL
           OR EXISTS (
                SELECT 1
                FROM projects p
                WHERE p.id = $1
                  AND p.owner_id = $4
           )
           OR EXISTS (
                SELECT 1
                FROM project_members m
                WHERE m.project_id = $1
                  AND m.user_id = $4
           )
        RETURNING id, project_id, title, description, status, assignee_id, created_at, updated_at
        "#,
    )
    .bind(project_id)
    .bind(&task.title)
    .bind(task.description.as_deref())
    .bind(task.assignee_id)
    .fetch_optional(pool)
    .await
}

/// Updates a task when the new assignee, if any, belongs to the project.
///
/// `Ok(None)` means either the task does not exist or the assignee is not a
/// participant; the handler tells those cases apart.
async fn apply_task_update(
    pool: &PgPool,
    project_id: i64,
    task_id: i64,
    update: &ValidTaskUpdate,
) -> Result<Option<Task>, sqlx::Error> {
    let (set_description, description) = match &update.description {
        Some(description) => (true, description.as_deref()),
        None => (false, None),
    };
    let (set_assignee, assignee_id) = match update.assignee_id {
        Some(assignee_id) => (true, assignee_id),
        None => (false, None),
    };

    sqlx::query_as::<_, Task>(
        r#"
        UPDATE tasks
        SET title = COALESCE($3, title),
            description = CASE WHEN $4 THEN $5 ELSE description END,
            status = COALESCE($6, status),
            assignee_id = CASE WHEN $7 THEN $8 ELSE assignee_id END,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $1
          AND project_id = $2
          AND (
                $8::bigint IS NULL
                OR NOT $7
                OR EXISTS (
                    SELECT 1
                    FROM projects p
                    WHERE p.id = $2
                      AND p.owner_id = $8
                )
                OR EXISTS (
                    SELECT 1
                    FROM project_members m
                    WHERE m.project_id = $2
                      AND m.user_id = $8
                )
          )
        RETURNING id, project_id, title, description, status, assignee_id, created_at, updated_at
        "#,
    )
    .bind(task_id)
    .bind(project_id)
    .bind(update.title.as_deref())
    .bind(set_description)
    .bind(description)
    .bind(update.status.map(TaskStatus::as_str))
    .bind(set_assignee)
    .bind(assignee_id)
    .fetch_optional(pool)
    .await
}

async fn delete_task_row(
    pool: &PgPool,
    project_id: i64,
    task_id: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        DELETE FROM tasks
        WHERE id = $1
          AND project_id = $2
        "#,
    )
    .bind(task_id)
    .bind(project_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

/// Handles `GET /projects/{project_id}/tasks`.
pub async fn list_tasks(
    State(pool): State<PgPool>,
    auth: AuthUser,
    path: Result<Path<i64>, PathRejection>,
) -> Response {
    let project_id = match parse_project_id(path) {
        Ok(project_id) => project_id,
        Err(response) => return response,
    };

    if let Err(response) = require_accessible_project(
        &pool,
        "GET /projects/{project_id}/tasks",
        project_id,
        auth.id,
    )
    .await
    {
        return response;
    }

    match list_tasks_for_project(&pool, project_id).await {
        Ok(tasks) => (StatusCode::OK, Json(ListTasksResponse { tasks })).into_response(),
        Err(error) => {
            log_database_error("GET /projects/{project_id}/tasks", &error);
            internal_error()
        }
    }
}

/// Handles `POST /projects/{project_id}/tasks`.
pub async fn create_task(
    State(pool): State<PgPool>,
    auth: AuthUser,
    path: Result<Path<i64>, PathRejection>,
    payload: Result<Json<CreateTaskRequest>, JsonRejection>,
) -> Response {
    let project_id = match parse_project_id(path) {
        Ok(project_id) => project_id,
        Err(response) => return response,
    };

    if let Err(response) = require_accessible_project(
        &pool,
        "POST /projects/{project_id}/tasks",
        project_id,
        auth.id,
    )
    .await
    {
        return response;
    }

    let Json(request) = match payload {
        Ok(payload) => payload,
        Err(_) => {
            return invalid_request(
                "request body must be valid JSON with title and an optional description",
            );
        }
    };

    let task = match request.validate() {
        Ok(task) => task,
        Err(error) => return invalid_request(error.message()),
    };

    match insert_task(&pool, project_id, &task).await {
        Ok(Some(task)) => (StatusCode::CREATED, Json(task)).into_response(),
        Ok(None) => invalid_assignee(),
        Err(error) => {
            log_database_error("POST /projects/{project_id}/tasks", &error);
            internal_error()
        }
    }
}

/// Handles `GET /projects/{project_id}/tasks/{task_id}`.
pub async fn get_task(
    State(pool): State<PgPool>,
    auth: AuthUser,
    path: Result<Path<(i64, i64)>, PathRejection>,
) -> Response {
    let (project_id, task_id) = match parse_task_path(path) {
        Ok(ids) => ids,
        Err(response) => return response,
    };

    if let Err(response) = require_accessible_project(
        &pool,
        "GET /projects/{project_id}/tasks/{task_id}",
        project_id,
        auth.id,
    )
    .await
    {
        return response;
    }

    match find_task(&pool, project_id, task_id).await {
        Ok(Some(task)) => (StatusCode::OK, Json(task)).into_response(),
        Ok(None) => task_not_found(),
        Err(error) => {
            log_database_error("GET /projects/{project_id}/tasks/{task_id}", &error);
            internal_error()
        }
    }
}

/// Handles `PATCH /projects/{project_id}/tasks/{task_id}`.
pub async fn update_task(
    State(pool): State<PgPool>,
    auth: AuthUser,
    path: Result<Path<(i64, i64)>, PathRejection>,
    payload: Result<Json<UpdateTaskRequest>, JsonRejection>,
) -> Response {
    let (project_id, task_id) = match parse_task_path(path) {
        Ok(ids) => ids,
        Err(response) => return response,
    };

    if let Err(response) = require_accessible_project(
        &pool,
        "PATCH /projects/{project_id}/tasks/{task_id}",
        project_id,
        auth.id,
    )
    .await
    {
        return response;
    }

    let Json(request) = match payload {
        Ok(payload) => payload,
        Err(_) => {
            return invalid_request(
                "request body must be valid JSON with an optional title, description, status and assignee_id",
            );
        }
    };

    let update = match request.validate() {
        Ok(update) => update,
        Err(error) => return invalid_request(error.message()),
    };

    match apply_task_update(&pool, project_id, task_id, &update).await {
        Ok(Some(task)) => (StatusCode::OK, Json(task)).into_response(),
        Ok(None) => match task_exists(&pool, project_id, task_id).await {
            Ok(true) => invalid_assignee(),
            Ok(false) => task_not_found(),
            Err(error) => {
                log_database_error("PATCH /projects/{project_id}/tasks/{task_id}", &error);
                internal_error()
            }
        },
        Err(error) => {
            log_database_error("PATCH /projects/{project_id}/tasks/{task_id}", &error);
            internal_error()
        }
    }
}

/// Handles `DELETE /projects/{project_id}/tasks/{task_id}`. Owner only.
pub async fn delete_task(
    State(pool): State<PgPool>,
    auth: AuthUser,
    path: Result<Path<(i64, i64)>, PathRejection>,
) -> Response {
    let (project_id, task_id) = match parse_task_path(path) {
        Ok(ids) => ids,
        Err(response) => return response,
    };

    let project = match require_accessible_project(
        &pool,
        "DELETE /projects/{project_id}/tasks/{task_id}",
        project_id,
        auth.id,
    )
    .await
    {
        Ok(project) => project,
        Err(response) => return response,
    };
    if let Err(response) = require_owner(&project, auth.id) {
        return response;
    }

    match delete_task_row(&pool, project_id, task_id).await {
        Ok(true) => (
            StatusCode::OK,
            Json(DeleteTaskResponse { status: "deleted" }),
        )
            .into_response(),
        Ok(false) => task_not_found(),
        Err(error) => {
            log_database_error("DELETE /projects/{project_id}/tasks/{task_id}", &error);
            internal_error()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CreateTaskRequest, MAX_TASK_DESCRIPTION_LENGTH, MAX_TASK_TITLE_LENGTH, TaskStatus,
        UpdateTaskRequest, ValidationError,
    };

    fn create(
        title: &str,
        description: Option<&str>,
        assignee_id: Option<i64>,
    ) -> CreateTaskRequest {
        CreateTaskRequest {
            title: title.to_owned(),
            description: description.map(str::to_owned),
            assignee_id,
        }
    }

    fn update(
        title: Option<&str>,
        description: Option<Option<&str>>,
        status: Option<&str>,
        assignee_id: Option<Option<i64>>,
    ) -> UpdateTaskRequest {
        UpdateTaskRequest {
            title: title.map(str::to_owned),
            description: description.map(|value| value.map(str::to_owned)),
            status: status.map(str::to_owned),
            assignee_id,
        }
    }

    #[test]
    fn create_trims_title_and_description() {
        let task = create("  Draft outline  ", Some("  Write it up  "), None)
            .validate()
            .expect("a valid task");

        assert_eq!(task.title, "Draft outline");
        assert_eq!(task.description.as_deref(), Some("Write it up"));
        assert_eq!(task.assignee_id, None);
    }

    #[test]
    fn create_maps_a_blank_description_to_null() {
        let task = create("Draft outline", Some("   \t\n "), None)
            .validate()
            .expect("a valid task");

        assert_eq!(task.description, None);
    }

    #[test]
    fn create_rejects_a_blank_title() {
        assert_eq!(
            create("   ", None, None).validate().unwrap_err(),
            ValidationError::TitleEmpty
        );
    }

    #[test]
    fn create_rejects_an_overlong_title() {
        let title = "a".repeat(MAX_TASK_TITLE_LENGTH + 1);

        assert_eq!(
            create(&title, None, None).validate().unwrap_err(),
            ValidationError::TitleTooLong
        );
    }

    #[test]
    fn create_accepts_a_title_at_the_maximum_length() {
        let title = "a".repeat(MAX_TASK_TITLE_LENGTH);

        assert_eq!(
            create(&title, None, None)
                .validate()
                .expect("title must fit")
                .title,
            title
        );
    }

    #[test]
    fn create_rejects_an_overlong_description() {
        let description = "a".repeat(MAX_TASK_DESCRIPTION_LENGTH + 1);

        assert_eq!(
            create("Draft outline", Some(&description), None)
                .validate()
                .unwrap_err(),
            ValidationError::DescriptionTooLong
        );
    }

    #[test]
    fn create_rejects_a_non_positive_assignee() {
        for assignee_id in [0, -1] {
            assert_eq!(
                create("Draft outline", None, Some(assignee_id))
                    .validate()
                    .unwrap_err(),
                ValidationError::InvalidAssignee
            );
        }
    }

    #[test]
    fn update_distinguishes_missing_and_null_fields() {
        let unchanged = update(Some("Renamed"), None, None, None)
            .validate()
            .expect("a title update");
        assert_eq!(unchanged.description, None);
        assert_eq!(unchanged.assignee_id, None);

        let cleared = update(None, Some(None), None, Some(None))
            .validate()
            .expect("a clear update");
        assert_eq!(cleared.description, Some(None));
        assert_eq!(cleared.assignee_id, Some(None));

        let replaced = update(None, Some(Some("  New  ")), None, Some(Some(7)))
            .validate()
            .expect("a replace update");
        assert_eq!(replaced.description, Some(Some("New".to_owned())));
        assert_eq!(replaced.assignee_id, Some(Some(7)));
    }

    #[test]
    fn update_parses_the_three_supported_statuses() {
        for (input, expected) in [
            ("todo", TaskStatus::Todo),
            ("in_progress", TaskStatus::InProgress),
            ("done", TaskStatus::Done),
        ] {
            let update = update(None, None, Some(input), None)
                .validate()
                .expect("a status update");

            assert_eq!(update.status, Some(expected));
            assert_eq!(update.status.map(TaskStatus::as_str), Some(input));
        }
    }

    #[test]
    fn update_rejects_an_unknown_status() {
        for input in ["blocked", "DONE", "in progress", ""] {
            assert_eq!(
                update(None, None, Some(input), None)
                    .validate()
                    .unwrap_err(),
                ValidationError::InvalidStatus
            );
        }
    }

    #[test]
    fn update_requires_at_least_one_field() {
        assert_eq!(
            update(None, None, None, None).validate().unwrap_err(),
            ValidationError::EmptyUpdate
        );
    }

    #[test]
    fn update_rejects_a_blank_title() {
        assert_eq!(
            update(Some("   "), None, None, None)
                .validate()
                .unwrap_err(),
            ValidationError::TitleEmpty
        );
    }
}
