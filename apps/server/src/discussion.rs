//! Project-scoped discussion messages.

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
use crate::errors::{internal_error, invalid_request, log_database_error};
use crate::projects::{parse_project_id, require_accessible_project};

pub const MAX_MESSAGE_LENGTH: usize = 2000;
const LATEST_MESSAGE_LIMIT: i64 = 50;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct DiscussionMessage {
    pub id: i64,
    pub project_id: i64,
    pub author_id: i64,
    pub author_name: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ListMessagesResponse {
    pub messages: Vec<DiscussionMessage>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMessageRequest {
    pub content: String,
}

async fn latest_messages(
    pool: &PgPool,
    project_id: i64,
) -> Result<Vec<DiscussionMessage>, sqlx::Error> {
    sqlx::query_as::<_, DiscussionMessage>(
        r#"
        SELECT selected.id, selected.project_id, selected.author_id,
               u.display_name AS author_name, selected.content, selected.created_at
        FROM (
            SELECT id, project_id, author_id, content, created_at
            FROM discussion_messages
            WHERE project_id = $1
            ORDER BY created_at DESC, id DESC
            LIMIT $2
        ) AS selected
        JOIN users u ON u.id = selected.author_id
        ORDER BY selected.created_at ASC, selected.id ASC
        "#,
    )
    .bind(project_id)
    .bind(LATEST_MESSAGE_LIMIT)
    .fetch_all(pool)
    .await
}

pub async fn list_messages(
    State(pool): State<PgPool>,
    auth: AuthUser,
    path: Result<Path<i64>, PathRejection>,
) -> Response {
    let project_id = match parse_project_id(path) {
        Ok(id) => id,
        Err(response) => return response,
    };

    if let Err(response) = require_accessible_project(
        &pool,
        "GET /projects/{project_id}/discussion/messages",
        project_id,
        auth.id,
    )
    .await
    {
        return response;
    }

    match latest_messages(&pool, project_id).await {
        Ok(messages) => (StatusCode::OK, Json(ListMessagesResponse { messages })).into_response(),
        Err(error) => {
            log_database_error("GET /projects/{project_id}/discussion/messages", &error);
            internal_error()
        }
    }
}

pub async fn create_message(
    State(pool): State<PgPool>,
    auth: AuthUser,
    path: Result<Path<i64>, PathRejection>,
    payload: Result<Json<CreateMessageRequest>, JsonRejection>,
) -> Response {
    let project_id = match parse_project_id(path) {
        Ok(id) => id,
        Err(response) => return response,
    };

    if let Err(response) = require_accessible_project(
        &pool,
        "POST /projects/{project_id}/discussion/messages",
        project_id,
        auth.id,
    )
    .await
    {
        return response;
    }

    let Json(request) = match payload {
        Ok(payload) => payload,
        Err(_) => return invalid_request("request body must be valid JSON with content"),
    };
    let content = request.content.trim();
    if content.is_empty() {
        return invalid_request("content must not be empty");
    }
    if content.chars().count() > MAX_MESSAGE_LENGTH {
        return invalid_request("content must be at most 2000 characters");
    }

    // Recheck project membership in the write statement. If a member was
    // removed after the access check, this inserts no row. FKs also make a
    // concurrent project deletion safe.
    let result = sqlx::query_as::<_, DiscussionMessage>(
        r#"
        INSERT INTO discussion_messages (project_id, author_id, content)
        SELECT p.id, $2, $3
        FROM projects p
        WHERE p.id = $1
          AND (p.owner_id = $2 OR EXISTS (
              SELECT 1 FROM project_members m
              WHERE m.project_id = p.id AND m.user_id = $2
          ))
        RETURNING id, project_id, author_id,
                  (SELECT display_name FROM users WHERE id = $2) AS author_name,
                  content, created_at
        "#,
    )
    .bind(project_id)
    .bind(auth.id)
    .bind(content)
    .fetch_optional(&pool)
    .await;

    match result {
        Ok(Some(message)) => (StatusCode::CREATED, Json(message)).into_response(),
        Ok(None) => crate::errors::not_found("project not found"),
        Err(error) => {
            log_database_error("POST /projects/{project_id}/discussion/messages", &error);
            internal_error()
        }
    }
}
