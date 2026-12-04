//! Typed HTTP client for the TeamSpace backend.
//!
//! Requests go to the Axum server described in `apps/server`. The bearer token
//! is only ever sent in the `Authorization` header and is never logged.
//!
//! The base URL defaults to the local development server and can be overridden
//! at build time with `TEAMSPACE_API_URL`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Backend base URL used when `TEAMSPACE_API_URL` is not set at build time.
const DEFAULT_API_BASE_URL: &str = "http://127.0.0.1:3000";

fn api_base_url() -> &'static str {
    match option_env!("TEAMSPACE_API_URL") {
        Some(url) => url,
        None => DEFAULT_API_BASE_URL,
    }
}

/// One pooled client so connections are reused across calls.
fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

/// The signed-in user, as returned by the auth endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub created_at: String,
}

/// A successful login.
#[derive(Debug, Clone, Deserialize)]
pub struct LoginResponse {
    pub token: String,
    /// Kept so the UI can warn about expiry in a later milestone.
    #[allow(dead_code)]
    pub expires_at: String,
}

/// A project owned by the current user.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub owner_id: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
struct ListProjectsResponse {
    projects: Vec<Project>,
}

/// A project participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemberRole {
    Owner,
    Member,
}

impl MemberRole {
    /// Label shown in the UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Member => "Member",
        }
    }
}

/// A member of a project, as returned by the members endpoints.
///
/// The owner is part of this list with the `owner` role; it is derived from
/// `projects.owner_id` on the server, not stored as a membership row.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Member {
    pub user_id: i64,
    pub email: String,
    pub display_name: String,
    pub role: MemberRole,
    pub joined_at: String,
}

#[derive(Debug, Deserialize)]
struct ListMembersResponse {
    members: Vec<Member>,
}

/// The three task states supported by the backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
}

impl TaskStatus {
    /// Every status, in workflow order.
    pub const ALL: [Self; 3] = [Self::Todo, Self::InProgress, Self::Done];

    /// Label shown in the UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "To do",
            Self::InProgress => "In progress",
            Self::Done => "Done",
        }
    }

    /// The value stored by the backend, also used as a `<select>` value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }

    /// Parses a `<select>` value. Unknown values are ignored by the UI.
    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "todo" => Some(Self::Todo),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            _ => None,
        }
    }

    /// Class for the status chip.
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Todo => "task-status task-status-todo",
            Self::InProgress => "task-status task-status-progress",
            Self::Done => "task-status task-status-done",
        }
    }
}

/// A task in a project.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Task {
    pub id: i64,
    pub project_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub status: TaskStatus,
    pub assignee_id: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

/// A message in a project's shared discussion.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DiscussionMessage {
    pub id: i64,
    pub project_id: i64,
    pub author_id: i64,
    pub author_name: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
struct ListDiscussionMessagesResponse {
    messages: Vec<DiscussionMessage>,
    #[serde(default)]
    next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DiscussionMessagesPage {
    pub messages: Vec<DiscussionMessage>,
    pub next_cursor: Option<String>,
}

#[derive(Serialize)]
struct CreateDiscussionMessageRequest<'a> {
    content: &'a str,
}

#[derive(Debug, Deserialize)]
struct ListTasksResponse {
    tasks: Vec<Task>,
}

/// The error body every failing endpoint returns.
#[derive(Debug, Default, Deserialize)]
struct ErrorBody {
    #[serde(default)]
    message: String,
}

/// A failed API call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    status: Option<u16>,
    message: String,
}

impl ApiError {
    fn network() -> Self {
        Self {
            status: None,
            message: String::new(),
        }
    }

    pub fn is_unauthorized(&self) -> bool {
        self.status == Some(401)
    }

    pub fn is_not_found(&self) -> bool {
        self.status == Some(404)
    }

    /// A message safe and useful to show in the UI.
    ///
    /// Validation messages from the API are shown as-is; server and network
    /// failures are replaced with a generic explanation.
    pub fn user_message(&self) -> String {
        match self.status {
            Some(401) => "Your session has expired. Please sign in again.".to_owned(),
            Some(403) => "Only the project owner can do that.".to_owned(),
            Some(404) => "That item no longer exists.".to_owned(),
            Some(status) if status >= 500 => {
                "The server had a problem. Please try again.".to_owned()
            }
            _ if !self.message.is_empty() => self.message.clone(),
            _ => "Something went wrong. Please try again.".to_owned(),
        }
    }
}

#[derive(Serialize)]
struct RegisterRequest<'a> {
    email: &'a str,
    password: &'a str,
    display_name: &'a str,
}

#[derive(Serialize)]
struct LoginRequest<'a> {
    email: &'a str,
    password: &'a str,
}

#[derive(Serialize)]
struct ProjectWrite<'a> {
    name: &'a str,
    description: Option<&'a str>,
}

#[derive(Serialize)]
struct AddMemberRequest<'a> {
    email: &'a str,
}

#[derive(Serialize)]
struct CreateTaskRequest<'a> {
    title: &'a str,
    description: Option<&'a str>,
    assignee_id: Option<i64>,
}

/// A partial task update.
///
/// Omitting a field leaves it unchanged; `Some(None)` for `description` or
/// `assignee_id` clears it. The UI always sends the fields it edits, so a quick
/// status change only sends `status` and cannot overwrite a concurrent edit.
#[derive(Debug, Default, Serialize)]
pub struct TaskPatch<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<TaskStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee_id: Option<Option<i64>>,
}

async fn read_json<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
) -> Result<T, ApiError> {
    let response = request.send().await.map_err(|_| ApiError::network())?;
    let status = response.status();

    if status.is_success() {
        return response.json::<T>().await.map_err(|_| ApiError::network());
    }

    let body = response.json::<ErrorBody>().await.unwrap_or_default();
    Err(ApiError {
        status: Some(status.as_u16()),
        message: body.message,
    })
}

async fn read_empty(request: reqwest::RequestBuilder) -> Result<(), ApiError> {
    let response = request.send().await.map_err(|_| ApiError::network())?;
    let status = response.status();

    if status.is_success() {
        return Ok(());
    }

    let body = response.json::<ErrorBody>().await.unwrap_or_default();
    Err(ApiError {
        status: Some(status.as_u16()),
        message: body.message,
    })
}

/// Creates an account and returns the stored user.
pub async fn register(email: &str, password: &str, display_name: &str) -> Result<User, ApiError> {
    read_json(
        http()
            .post(format!("{}/auth/register", api_base_url()))
            .json(&RegisterRequest {
                email,
                password,
                display_name,
            }),
    )
    .await
}

/// Exchanges credentials for a bearer token.
pub async fn login(email: &str, password: &str) -> Result<LoginResponse, ApiError> {
    read_json(
        http()
            .post(format!("{}/auth/login", api_base_url()))
            .json(&LoginRequest { email, password }),
    )
    .await
}

/// Loads the user that owns the current session.
pub async fn me(token: &str) -> Result<User, ApiError> {
    read_json(
        http()
            .get(format!("{}/auth/me", api_base_url()))
            .bearer_auth(token),
    )
    .await
}

/// Revokes the current session server-side.
pub async fn logout(token: &str) -> Result<(), ApiError> {
    read_empty(
        http()
            .post(format!("{}/auth/logout", api_base_url()))
            .bearer_auth(token),
    )
    .await
}

/// Lists the projects the current user owns.
pub async fn list_projects(token: &str) -> Result<Vec<Project>, ApiError> {
    let response: ListProjectsResponse = read_json(
        http()
            .get(format!("{}/projects", api_base_url()))
            .bearer_auth(token),
    )
    .await?;

    Ok(response.projects)
}

/// Creates a project. A blank description is sent as `null`.
pub async fn create_project(
    token: &str,
    name: &str,
    description: Option<&str>,
) -> Result<Project, ApiError> {
    read_json(
        http()
            .post(format!("{}/projects", api_base_url()))
            .bearer_auth(token)
            .json(&ProjectWrite { name, description }),
    )
    .await
}

/// Loads one project.
pub async fn get_project(token: &str, project_id: i64) -> Result<Project, ApiError> {
    read_json(
        http()
            .get(format!("{}/projects/{project_id}", api_base_url()))
            .bearer_auth(token),
    )
    .await
}

/// Replaces the editable fields of a project.
///
/// `description: None` clears the description on the server.
pub async fn update_project(
    token: &str,
    project_id: i64,
    name: &str,
    description: Option<&str>,
) -> Result<Project, ApiError> {
    read_json(
        http()
            .patch(format!("{}/projects/{project_id}", api_base_url()))
            .bearer_auth(token)
            .json(&ProjectWrite { name, description }),
    )
    .await
}

/// Deletes a project.
pub async fn delete_project(token: &str, project_id: i64) -> Result<(), ApiError> {
    read_empty(
        http()
            .delete(format!("{}/projects/{project_id}", api_base_url()))
            .bearer_auth(token),
    )
    .await
}

/// Lists the participants of a project. The owner is included first.
pub async fn list_members(token: &str, project_id: i64) -> Result<Vec<Member>, ApiError> {
    let response: ListMembersResponse = read_json(
        http()
            .get(format!("{}/projects/{project_id}/members", api_base_url()))
            .bearer_auth(token),
    )
    .await?;

    Ok(response.members)
}

/// Adds an existing account to a project by email. Owner only.
pub async fn add_member(token: &str, project_id: i64, email: &str) -> Result<Member, ApiError> {
    read_json(
        http()
            .post(format!("{}/projects/{project_id}/members", api_base_url()))
            .bearer_auth(token)
            .json(&AddMemberRequest { email }),
    )
    .await
}

/// Removes a member from a project. Owner only.
pub async fn remove_member(token: &str, project_id: i64, user_id: i64) -> Result<(), ApiError> {
    read_empty(
        http()
            .delete(format!(
                "{}/projects/{project_id}/members/{user_id}",
                api_base_url()
            ))
            .bearer_auth(token),
    )
    .await
}

/// Lists the tasks of a project, newest first.
pub async fn list_tasks(token: &str, project_id: i64) -> Result<Vec<Task>, ApiError> {
    let response: ListTasksResponse = read_json(
        http()
            .get(format!("{}/projects/{project_id}/tasks", api_base_url()))
            .bearer_auth(token),
    )
    .await?;

    Ok(response.tasks)
}

/// Loads the latest page or the next older page of a project's discussion.
pub async fn list_discussion_messages_page(
    token: &str,
    project_id: i64,
    cursor: Option<&str>,
) -> Result<DiscussionMessagesPage, ApiError> {
    let mut request = http()
        .get(format!(
            "{}/projects/{project_id}/discussion/messages",
            api_base_url()
        ))
        .bearer_auth(token);
    if let Some(cursor) = cursor {
        request = request.query(&[("cursor", cursor)]);
    }
    let response: ListDiscussionMessagesResponse = read_json(request).await?;
    Ok(DiscussionMessagesPage {
        messages: response.messages,
        next_cursor: response.next_cursor,
    })
}

/// Sends a message to a project's discussion.
pub async fn create_discussion_message(
    token: &str,
    project_id: i64,
    content: &str,
) -> Result<DiscussionMessage, ApiError> {
    read_json(
        http()
            .post(format!(
                "{}/projects/{project_id}/discussion/messages",
                api_base_url()
            ))
            .bearer_auth(token)
            .json(&CreateDiscussionMessageRequest { content }),
    )
    .await
}

/// Loads one task.
///
/// The task list already carries every field the UI shows, so this is kept for
/// a future task detail screen and for targeted refreshes.
#[allow(dead_code)]
pub async fn get_task(token: &str, project_id: i64, task_id: i64) -> Result<Task, ApiError> {
    read_json(
        http()
            .get(format!(
                "{}/projects/{project_id}/tasks/{task_id}",
                api_base_url()
            ))
            .bearer_auth(token),
    )
    .await
}

/// Creates a task in a project. A blank description or assignee is sent as
/// `null`.
pub async fn create_task(
    token: &str,
    project_id: i64,
    title: &str,
    description: Option<&str>,
    assignee_id: Option<i64>,
) -> Result<Task, ApiError> {
    read_json(
        http()
            .post(format!("{}/projects/{project_id}/tasks", api_base_url()))
            .bearer_auth(token)
            .json(&CreateTaskRequest {
                title,
                description,
                assignee_id,
            }),
    )
    .await
}

/// Applies a partial update to a task.
pub async fn update_task(
    token: &str,
    project_id: i64,
    task_id: i64,
    patch: &TaskPatch<'_>,
) -> Result<Task, ApiError> {
    read_json(
        http()
            .patch(format!(
                "{}/projects/{project_id}/tasks/{task_id}",
                api_base_url()
            ))
            .bearer_auth(token)
            .json(patch),
    )
    .await
}

/// Deletes a task. Owner only.
pub async fn delete_task(token: &str, project_id: i64, task_id: i64) -> Result<(), ApiError> {
    read_empty(
        http()
            .delete(format!(
                "{}/projects/{project_id}/tasks/{task_id}",
                api_base_url()
            ))
            .bearer_auth(token),
    )
    .await
}
