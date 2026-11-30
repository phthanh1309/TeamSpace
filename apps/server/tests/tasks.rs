//! Integration tests for the task API.
//!
//! The tests need a running PostgreSQL instance configured through
//! `DATABASE_URL` (loaded from the workspace `.env` when present). Each test
//! works in its own temporary schema and never touches the `public` schema.
//! When `DATABASE_URL` is not set the tests report a skip instead of failing.

mod support;

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{
    ApiResponse, TestSchema, apply_all_up_migrations, apply_sql_file, create_project, database_url,
    down_migration_file, register_and_login, send, send_raw, setup, up_migration_files,
};

fn assert_no_internal_details(body: &str) {
    for fragment in [
        "SQLSTATE",
        "duplicate key",
        "password",
        "password_hash",
        support::TEST_PASSWORD,
    ] {
        assert!(
            !body.contains(fragment),
            "response must not expose {fragment:?}: {body}"
        );
    }
}

async fn add_member(app: &Router, token: &str, project_id: i64, email: &str) -> ApiResponse {
    send(
        app,
        "POST",
        &format!("/projects/{project_id}/members"),
        Some(json!({ "email": email })),
        Some(token),
    )
    .await
}

async fn create_task(app: &Router, token: &str, project_id: i64, body: Value) -> ApiResponse {
    send(
        app,
        "POST",
        &format!("/projects/{project_id}/tasks"),
        Some(body),
        Some(token),
    )
    .await
}

async fn list_tasks(app: &Router, token: &str, project_id: i64) -> ApiResponse {
    send(
        app,
        "GET",
        &format!("/projects/{project_id}/tasks"),
        None,
        Some(token),
    )
    .await
}

async fn get_task(app: &Router, token: &str, project_id: i64, task_id: i64) -> ApiResponse {
    send(
        app,
        "GET",
        &format!("/projects/{project_id}/tasks/{task_id}"),
        None,
        Some(token),
    )
    .await
}

async fn patch_task(
    app: &Router,
    token: &str,
    project_id: i64,
    task_id: i64,
    body: Value,
) -> ApiResponse {
    send(
        app,
        "PATCH",
        &format!("/projects/{project_id}/tasks/{task_id}"),
        Some(body),
        Some(token),
    )
    .await
}

async fn delete_task(app: &Router, token: &str, project_id: i64, task_id: i64) -> ApiResponse {
    send(
        app,
        "DELETE",
        &format!("/projects/{project_id}/tasks/{task_id}"),
        None,
        Some(token),
    )
    .await
}

fn task_ids(response: &ApiResponse) -> Vec<i64> {
    response.json["tasks"]
        .as_array()
        .expect("tasks array")
        .iter()
        .map(|task| task["id"].as_i64().expect("numeric task id"))
        .collect()
}

async fn task_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM tasks")
        .fetch_one(pool)
        .await
        .expect("count tasks")
}

async fn insert_task_raw(
    pool: &PgPool,
    project_id: i64,
    title: &str,
    description: Option<&str>,
    status: &str,
    assignee_id: Option<i64>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO tasks (project_id, title, description, status, assignee_id)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(project_id)
    .bind(title)
    .bind(description)
    .bind(status)
    .bind(assignee_id)
    .fetch_one(pool)
    .await
}

#[tokio::test]
async fn task_endpoints_require_authentication() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task authentication test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let task_id = create_task(&app, &owner_token, project_id, json!({ "title": "Draft" }))
        .await
        .json["id"]
        .as_i64()
        .expect("numeric task id");

    let cases = [
        ("GET", format!("/projects/{project_id}/tasks"), None),
        (
            "POST",
            format!("/projects/{project_id}/tasks"),
            Some(json!({ "title": "Anon" })),
        ),
        (
            "GET",
            format!("/projects/{project_id}/tasks/{task_id}"),
            None,
        ),
        (
            "PATCH",
            format!("/projects/{project_id}/tasks/{task_id}"),
            Some(json!({ "title": "Anon" })),
        ),
        (
            "DELETE",
            format!("/projects/{project_id}/tasks/{task_id}"),
            None,
        ),
    ];

    for (method, uri, body) in cases {
        let response = send(&app, method, &uri, body, None).await;
        assert_eq!(
            response.status,
            StatusCode::UNAUTHORIZED,
            "{method} {uri} must require a token: {}",
            response.body
        );
    }

    assert_eq!(
        task_count(&schema.pool).await,
        1,
        "unauthenticated requests must not create tasks"
    );

    schema.cleanup().await;
}

#[tokio::test]
async fn owner_creates_a_task_with_defaults() {
    let Some((_schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task creation test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;

    let response = create_task(
        &app,
        &owner_token,
        project_id,
        json!({ "title": "  Draft outline  ", "description": "   " }),
    )
    .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_no_internal_details(&response.body);

    assert_eq!(response.json["project_id"], project_id);
    assert_eq!(response.json["title"], "Draft outline");
    assert_eq!(response.json["description"], Value::Null);
    assert_eq!(response.json["status"], "todo");
    assert_eq!(response.json["assignee_id"], Value::Null);
    assert!(
        response.json["created_at"].is_string(),
        "created_at must be present: {}",
        response.body
    );
    assert!(
        response.json["updated_at"].is_string(),
        "updated_at must be present: {}",
        response.body
    );
}

#[tokio::test]
async fn member_can_create_and_read_tasks() {
    let Some((_schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping member task test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let (_member_id, member_token) = register_and_login(&app, "bob@example.com", "Bob").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let added = add_member(&app, &owner_token, project_id, "bob@example.com").await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);

    let created = create_task(
        &app,
        &member_token,
        project_id,
        json!({ "title": "Collect requirements", "description": "Ask the team." }),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    let listed = list_tasks(&app, &member_token, project_id).await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
    assert_eq!(task_ids(&listed), vec![task_id]);

    let fetched = get_task(&app, &member_token, project_id, task_id).await;
    assert_eq!(fetched.status, StatusCode::OK, "{}", fetched.body);
    assert_eq!(fetched.json["title"], "Collect requirements");
    assert_eq!(fetched.json["description"], "Ask the team.");
}

#[tokio::test]
async fn outsider_cannot_access_tasks() {
    let Some((_schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task outsider test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let (_outsider_id, outsider_token) =
        register_and_login(&app, "carol@example.com", "Carol").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let created = create_task(&app, &owner_token, project_id, json!({ "title": "Draft" })).await;
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    let cases = [
        list_tasks(&app, &outsider_token, project_id).await,
        create_task(
            &app,
            &outsider_token,
            project_id,
            json!({ "title": "Nope" }),
        )
        .await,
        get_task(&app, &outsider_token, project_id, task_id).await,
        patch_task(
            &app,
            &outsider_token,
            project_id,
            task_id,
            json!({ "title": "Nope" }),
        )
        .await,
        delete_task(&app, &outsider_token, project_id, task_id).await,
    ];

    for response in cases {
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{}", response.body);
        assert_no_internal_details(&response.body);
    }

    // The task is untouched.
    let fetched = get_task(&app, &owner_token, project_id, task_id).await;
    assert_eq!(fetched.status, StatusCode::OK, "{}", fetched.body);
    assert_eq!(fetched.json["title"], "Draft");
}

#[tokio::test]
async fn tasks_are_scoped_to_their_project() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task scoping test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let first = create_project(&app, &owner_token, "First").await;
    let second = create_project(&app, &owner_token, "Second").await;

    let created = create_task(
        &app,
        &owner_token,
        first,
        json!({ "title": "Only in first" }),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    let second_list = list_tasks(&app, &owner_token, second).await;
    assert_eq!(second_list.status, StatusCode::OK, "{}", second_list.body);
    assert!(task_ids(&second_list).is_empty());

    assert_eq!(
        get_task(&app, &owner_token, second, task_id).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        patch_task(
            &app,
            &owner_token,
            second,
            task_id,
            json!({ "title": "Moved" })
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        delete_task(&app, &owner_token, second, task_id)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks WHERE id = $1")
        .bind(task_id)
        .fetch_one(&schema.pool)
        .await
        .expect("count the task");
    assert_eq!(remaining, 1, "a cross-project request must not delete");
}

#[tokio::test]
async fn list_returns_newest_first() {
    let Some((_schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task ordering test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;

    let mut ids = Vec::new();
    for title in ["First", "Second", "Third"] {
        let created = create_task(&app, &owner_token, project_id, json!({ "title": title })).await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        ids.push(created.json["id"].as_i64().expect("numeric task id"));
    }

    let listed = list_tasks(&app, &owner_token, project_id).await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);

    ids.reverse();
    assert_eq!(task_ids(&listed), ids);
}

#[tokio::test]
async fn invalid_task_requests_are_rejected() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task validation test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let created = create_task(&app, &owner_token, project_id, json!({ "title": "Draft" })).await;
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    let overlong_title = "a".repeat(server::tasks::MAX_TASK_TITLE_LENGTH + 1);
    let overlong_description = "a".repeat(server::tasks::MAX_TASK_DESCRIPTION_LENGTH + 1);

    let invalid_creates = [
        json!({ "title": "   " }),
        json!({ "title": "" }),
        json!({ "title": overlong_title }),
        json!({ "title": "Draft", "description": overlong_description }),
        json!({ "title": "Draft", "assignee_id": 0 }),
        json!({ "title": "Draft", "assignee_id": -5 }),
        json!({ "title": "Draft", "assignee_id": "nope" }),
    ];

    for body in invalid_creates {
        let response = create_task(&app, &owner_token, project_id, body).await;
        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "{}",
            response.body
        );
        assert_no_internal_details(&response.body);
    }

    let malformed = send_raw(
        &app,
        "POST",
        &format!("/projects/{project_id}/tasks"),
        Some("{\"title\":"),
        Some(&owner_token),
    )
    .await;
    assert_eq!(
        malformed.status,
        StatusCode::BAD_REQUEST,
        "{}",
        malformed.body
    );

    let invalid_updates = [
        json!({}),
        json!({ "title": "   " }),
        json!({ "status": "blocked" }),
        json!({ "status": "DONE" }),
        json!({ "assignee_id": 0 }),
    ];

    for body in invalid_updates {
        let response = patch_task(&app, &owner_token, project_id, task_id, body).await;
        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "{}",
            response.body
        );
    }

    let malformed_patch = send_raw(
        &app,
        "PATCH",
        &format!("/projects/{project_id}/tasks/{task_id}"),
        Some("{\"status\":"),
        Some(&owner_token),
    )
    .await;
    assert_eq!(
        malformed_patch.status,
        StatusCode::BAD_REQUEST,
        "{}",
        malformed_patch.body
    );

    for uri in [
        "/projects/0/tasks".to_owned(),
        "/projects/not-a-number/tasks".to_owned(),
        format!("/projects/{project_id}/tasks/0"),
        format!("/projects/{project_id}/tasks/not-a-number"),
    ] {
        let response = send(&app, "GET", &uri, None, Some(&owner_token)).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{}", response.body);
    }

    let missing_project =
        create_task(&app, &owner_token, 999_999, json!({ "title": "Draft" })).await;
    assert_eq!(
        missing_project.status,
        StatusCode::NOT_FOUND,
        "{}",
        missing_project.body
    );

    let missing_task = get_task(&app, &owner_token, project_id, 999_999).await;
    assert_eq!(
        missing_task.status,
        StatusCode::NOT_FOUND,
        "{}",
        missing_task.body
    );

    assert_eq!(
        task_count(&schema.pool).await,
        1,
        "invalid requests must not create tasks"
    );
}

#[tokio::test]
async fn member_can_update_a_task() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task update test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let (_member_id, member_token) = register_and_login(&app, "bob@example.com", "Bob").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let added = add_member(&app, &owner_token, project_id, "bob@example.com").await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);

    let created = create_task(
        &app,
        &member_token,
        project_id,
        json!({ "title": "Draft", "description": "First pass" }),
    )
    .await;
    let task_id = created.json["id"].as_i64().expect("numeric task id");
    let created_at = created.json["created_at"].clone();

    let updated = patch_task(
        &app,
        &member_token,
        project_id,
        task_id,
        json!({
            "title": "  Final draft  ",
            "description": "  Polished  ",
            "status": "in_progress",
        }),
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.body);
    assert_eq!(updated.json["title"], "Final draft");
    assert_eq!(updated.json["description"], "Polished");
    assert_eq!(updated.json["status"], "in_progress");
    assert_eq!(updated.json["created_at"], created_at);

    let done = patch_task(
        &app,
        &member_token,
        project_id,
        task_id,
        json!({ "status": "done", "description": "   " }),
    )
    .await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    assert_eq!(done.json["status"], "done");
    assert_eq!(done.json["description"], Value::Null);

    let stored: String = sqlx::query_scalar("SELECT status FROM tasks WHERE id = $1")
        .bind(task_id)
        .fetch_one(&schema.pool)
        .await
        .expect("read the stored status");
    assert_eq!(stored, "done");
}

#[tokio::test]
async fn member_cannot_delete_a_task() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping member task deletion test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let (_member_id, member_token) = register_and_login(&app, "bob@example.com", "Bob").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let added = add_member(&app, &owner_token, project_id, "bob@example.com").await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    let created = create_task(&app, &owner_token, project_id, json!({ "title": "Draft" })).await;
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    let response = delete_task(&app, &member_token, project_id, task_id).await;
    assert_eq!(response.status, StatusCode::FORBIDDEN, "{}", response.body);
    assert_no_internal_details(&response.body);

    assert_eq!(task_count(&schema.pool).await, 1);

    let fetched = get_task(&app, &member_token, project_id, task_id).await;
    assert_eq!(fetched.status, StatusCode::OK, "{}", fetched.body);
}

#[tokio::test]
async fn owner_deletes_a_task() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping owner task deletion test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let created = create_task(&app, &owner_token, project_id, json!({ "title": "Draft" })).await;
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    let deleted = delete_task(&app, &owner_token, project_id, task_id).await;
    assert_eq!(deleted.status, StatusCode::OK, "{}", deleted.body);
    assert_eq!(deleted.json["status"], "deleted");
    assert_no_internal_details(&deleted.body);

    assert_eq!(
        get_task(&app, &owner_token, project_id, task_id)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(task_count(&schema.pool).await, 0);

    let again = delete_task(&app, &owner_token, project_id, task_id).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND, "{}", again.body);
}

#[tokio::test]
async fn assignee_must_be_a_project_participant() {
    let Some((_schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task assignee test");
        return;
    };

    let (owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let (member_id, member_token) = register_and_login(&app, "bob@example.com", "Bob").await;
    let (outsider_id, _outsider_token) =
        register_and_login(&app, "carol@example.com", "Carol").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let added = add_member(&app, &owner_token, project_id, "bob@example.com").await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);

    // A registered user who is not a participant is rejected with the same
    // generic message as an id that does not exist at all.
    for assignee_id in [outsider_id, owner_id + 100_000] {
        let response = create_task(
            &app,
            &owner_token,
            project_id,
            json!({ "title": "Draft", "assignee_id": assignee_id }),
        )
        .await;
        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "{}",
            response.body
        );
        assert_no_internal_details(&response.body);
    }

    // The owner and an ordinary member are both valid assignees.
    for assignee_id in [owner_id, member_id] {
        let response = create_task(
            &app,
            &owner_token,
            project_id,
            json!({ "title": "Assigned", "assignee_id": assignee_id }),
        )
        .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        assert_eq!(response.json["assignee_id"], assignee_id);
    }

    // Reassigning to an outsider is rejected and the stored value is unchanged.
    let created = create_task(
        &app,
        &owner_token,
        project_id,
        json!({ "title": "Keep member", "assignee_id": member_id }),
    )
    .await;
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    let rejected = patch_task(
        &app,
        &owner_token,
        project_id,
        task_id,
        json!({ "assignee_id": outsider_id }),
    )
    .await;
    assert_eq!(
        rejected.status,
        StatusCode::BAD_REQUEST,
        "{}",
        rejected.body
    );

    let fetched = get_task(&app, &member_token, project_id, task_id).await;
    assert_eq!(fetched.status, StatusCode::OK, "{}", fetched.body);
    assert_eq!(fetched.json["assignee_id"], member_id);
}

#[tokio::test]
async fn patch_distinguishes_missing_and_null_assignee() {
    let Some((_schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping task unassign test");
        return;
    };

    let (_owner_id, owner_token) = register_and_login(&app, "alice@example.com", "Alice").await;
    let (member_id, _member_token) = register_and_login(&app, "bob@example.com", "Bob").await;
    let project_id = create_project(&app, &owner_token, "Capstone").await;
    let added = add_member(&app, &owner_token, project_id, "bob@example.com").await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);

    let created = create_task(
        &app,
        &owner_token,
        project_id,
        json!({ "title": "Assigned", "assignee_id": member_id }),
    )
    .await;
    let task_id = created.json["id"].as_i64().expect("numeric task id");

    // Omitting assignee_id keeps the current assignee.
    let renamed = patch_task(
        &app,
        &owner_token,
        project_id,
        task_id,
        json!({ "title": "Renamed" }),
    )
    .await;
    assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.body);
    assert_eq!(renamed.json["assignee_id"], member_id);

    // An explicit null clears it.
    let unassigned = patch_task(
        &app,
        &owner_token,
        project_id,
        task_id,
        json!({ "assignee_id": Value::Null }),
    )
    .await;
    assert_eq!(unassigned.status, StatusCode::OK, "{}", unassigned.body);
    assert_eq!(unassigned.json["assignee_id"], Value::Null);

    let cleared = patch_task(
        &app,
        &owner_token,
        project_id,
        task_id,
        json!({ "description": Value::Null }),
    )
    .await;
    assert_eq!(cleared.status, StatusCode::OK, "{}", cleared.body);
    assert_eq!(cleared.json["description"], Value::Null);
}

#[tokio::test]
async fn task_schema_enforces_its_invariants() {
    let Some(url) = database_url() else {
        eprintln!("DATABASE_URL is not set; skipping task schema test");
        return;
    };

    let schema = TestSchema::new(&url).await;
    apply_all_up_migrations(&schema.pool).await;

    let owner_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (email, password_hash, display_name)
         VALUES ('owner@example.com', 'hash', 'Owner') RETURNING id",
    )
    .fetch_one(&schema.pool)
    .await
    .expect("insert the owner");

    let assignee_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (email, password_hash, display_name)
         VALUES ('assignee@example.com', 'hash', 'Assignee') RETURNING id",
    )
    .fetch_one(&schema.pool)
    .await
    .expect("insert the assignee");

    let project_id: i64 = sqlx::query_scalar(
        "INSERT INTO projects (name, owner_id) VALUES ('Capstone', $1) RETURNING id",
    )
    .bind(owner_id)
    .fetch_one(&schema.pool)
    .await
    .expect("insert the project");

    // The status is a closed set enforced by the database, not only the handler.
    support::assert_sqlstate(
        insert_task_raw(&schema.pool, project_id, "Valid", None, "blocked", None)
            .await
            .unwrap_err(),
        "23514",
    );

    // A blank title is rejected by the database.
    support::assert_sqlstate(
        insert_task_raw(&schema.pool, project_id, "   ", None, "todo", None)
            .await
            .unwrap_err(),
        "23514",
    );

    // The description cap is enforced in the database too.
    let overlong = "a".repeat(server::tasks::MAX_TASK_DESCRIPTION_LENGTH + 1);
    support::assert_sqlstate(
        insert_task_raw(
            &schema.pool,
            project_id,
            "Valid",
            Some(&overlong),
            "todo",
            None,
        )
        .await
        .unwrap_err(),
        "23514",
    );

    // Foreign keys reject unknown projects and unknown assignees.
    support::assert_sqlstate(
        insert_task_raw(&schema.pool, project_id + 999, "Valid", None, "todo", None)
            .await
            .unwrap_err(),
        "23503",
    );
    support::assert_sqlstate(
        insert_task_raw(
            &schema.pool,
            project_id,
            "Valid",
            None,
            "todo",
            Some(assignee_id + 999),
        )
        .await
        .unwrap_err(),
        "23503",
    );

    let task_id = insert_task_raw(
        &schema.pool,
        project_id,
        "Valid",
        None,
        "todo",
        Some(assignee_id),
    )
    .await
    .expect("insert a valid task");

    // Deleting the assignee keeps the task and clears the assignment.
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(assignee_id)
        .execute(&schema.pool)
        .await
        .expect("delete the assignee");
    let assignee: Option<i64> = sqlx::query_scalar("SELECT assignee_id FROM tasks WHERE id = $1")
        .bind(task_id)
        .fetch_one(&schema.pool)
        .await
        .expect("read the task assignee");
    assert_eq!(
        assignee, None,
        "deleting a user must unassign their tasks instead of deleting them"
    );

    // Deleting the project cascades to its tasks.
    sqlx::query("DELETE FROM projects WHERE id = $1")
        .bind(project_id)
        .execute(&schema.pool)
        .await
        .expect("delete the project");
    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks")
        .fetch_one(&schema.pool)
        .await
        .expect("count tasks");
    assert_eq!(remaining, 0, "project deletion must cascade tasks");

    // The down migration drops only the tasks table and the up migration
    // restores it. Migrations created after `create_tasks` must be rolled back
    // first, newest first, so a dependent table is never dropped out of order.
    let migrations = up_migration_files();
    let tasks_index = migrations
        .iter()
        .position(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains("create_tasks"))
        })
        .expect("the tasks migration must exist");

    for path in migrations[tasks_index + 1..].iter().rev() {
        apply_sql_file(&schema.pool, &down_migration_file(path)).await;
    }
    apply_sql_file(&schema.pool, &down_migration_file(&migrations[tasks_index])).await;

    let tasks_table: Option<String> = sqlx::query_scalar("SELECT to_regclass('tasks')::text")
        .fetch_one(&schema.pool)
        .await
        .expect("look up the tasks table");
    assert_eq!(tasks_table, None, "the down migration must drop tasks");

    let projects_table: Option<String> = sqlx::query_scalar("SELECT to_regclass('projects')::text")
        .fetch_one(&schema.pool)
        .await
        .expect("look up the projects table");
    assert!(
        projects_table.is_some(),
        "the tasks down migration must not touch projects"
    );

    apply_sql_file(&schema.pool, &migrations[tasks_index]).await;
    let tasks_table: Option<String> = sqlx::query_scalar("SELECT to_regclass('tasks')::text")
        .fetch_one(&schema.pool)
        .await
        .expect("look up the tasks table after re-applying");
    assert!(
        tasks_table.is_some(),
        "the up migration must be re-applicable"
    );

    schema.cleanup().await;
}
