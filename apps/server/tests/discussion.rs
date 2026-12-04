//! Integration tests for project discussion access and message history.

mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::{create_project, register_and_login, send, setup};

fn messages_uri(project_id: i64) -> String {
    format!("/projects/{project_id}/discussion/messages")
}

async fn add_member(app: &axum::Router, token: &str, project_id: i64, email: &str) {
    let result = send(
        app,
        "POST",
        &format!("/projects/{project_id}/members"),
        Some(json!({ "email": email })),
        Some(token),
    )
    .await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
}

async fn post(
    app: &axum::Router,
    project_id: i64,
    token: Option<&str>,
    content: &str,
) -> support::ApiResponse {
    send(
        app,
        "POST",
        &messages_uri(project_id),
        Some(json!({ "content": content })),
        token,
    )
    .await
}

async fn get(app: &axum::Router, project_id: i64, token: Option<&str>) -> support::ApiResponse {
    send(app, "GET", &messages_uri(project_id), None, token).await
}

async fn get_before(
    app: &axum::Router,
    project_id: i64,
    token: Option<&str>,
    cursor: &str,
) -> support::ApiResponse {
    send(
        app,
        "GET",
        &format!("{}?cursor={cursor}", messages_uri(project_id)),
        None,
        token,
    )
    .await
}

#[tokio::test]
async fn owner_and_current_member_can_read_and_send_messages() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping discussion access test");
        return;
    };
    let (_owner_id, owner_token) = register_and_login(&app, "owner@example.com", "Owner").await;
    let (_member_id, member_token) = register_and_login(&app, "member@example.com", "Member").await;
    let project_id = create_project(&app, &owner_token, "Discussion project").await;
    add_member(&app, &owner_token, project_id, "member@example.com").await;

    let owner_send = post(&app, project_id, Some(&owner_token), "Owner says hello").await;
    assert_eq!(
        owner_send.status,
        StatusCode::CREATED,
        "{}",
        owner_send.body
    );
    assert_eq!(owner_send.json["author_name"], "Owner");

    let member_send = post(&app, project_id, Some(&member_token), "Member replies").await;
    assert_eq!(
        member_send.status,
        StatusCode::CREATED,
        "{}",
        member_send.body
    );

    for token in [&owner_token, &member_token] {
        let listed = get(&app, project_id, Some(token)).await;
        assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
        assert_eq!(listed.json["messages"].as_array().unwrap().len(), 2);
    }

    schema.cleanup().await;
}

#[tokio::test]
async fn outsiders_and_unauthenticated_users_cannot_access_discussion() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping discussion authorization test");
        return;
    };
    let (_owner_id, owner_token) = register_and_login(&app, "owner@example.com", "Owner").await;
    let (_outsider_id, outsider_token) =
        register_and_login(&app, "outsider@example.com", "Outsider").await;
    let project_id = create_project(&app, &owner_token, "Private discussion").await;

    assert_eq!(
        get(&app, project_id, Some(&outsider_token)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        post(&app, project_id, Some(&outsider_token), "No access")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get(&app, project_id, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        post(&app, project_id, None, "Anonymous").await.status,
        StatusCode::UNAUTHORIZED
    );

    schema.cleanup().await;
}

#[tokio::test]
async fn validates_message_content_and_returns_latest_fifty_in_chronological_order() {
    let Some((schema, app)) = setup().await else {
        eprintln!("DATABASE_URL is not set; skipping discussion validation test");
        return;
    };
    let (_owner_id, token) = register_and_login(&app, "owner@example.com", "Owner").await;
    let project_id = create_project(&app, &token, "History").await;

    assert_eq!(
        post(&app, project_id, Some(&token), " \n ").await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        post(&app, project_id, Some(&token), &"x".repeat(2001))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );

    let trimmed = post(&app, project_id, Some(&token), "  first message  ").await;
    assert_eq!(trimmed.status, StatusCode::CREATED, "{}", trimmed.body);
    assert_eq!(trimmed.json["content"], "first message");
    for index in 1..55 {
        let response = post(&app, project_id, Some(&token), &format!("message {index}")).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    }

    let listed = get(&app, project_id, Some(&token)).await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
    let history = listed.json["messages"].as_array().expect("messages array");
    assert_eq!(history.len(), 50);
    assert_eq!(history.first().unwrap()["content"], "message 5");
    assert_eq!(history.last().unwrap()["content"], "message 54");
    let cursor = listed.json["next_cursor"]
        .as_str()
        .expect("older page cursor");
    let ids: Vec<i64> = history
        .iter()
        .map(|message| message["id"].as_i64().unwrap())
        .collect();
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));

    let older = get_before(&app, project_id, Some(&token), cursor).await;
    assert_eq!(older.status, StatusCode::OK, "{}", older.body);
    let older_messages = older.json["messages"].as_array().expect("messages array");
    assert_eq!(older_messages.len(), 5);
    assert_eq!(older_messages.first().unwrap()["content"], "first message");
    assert_eq!(older_messages.last().unwrap()["content"], "message 4");
    assert!(older.json["next_cursor"].is_null());

    let malformed = get_before(&app, project_id, Some(&token), "not-a-cursor").await;
    assert_eq!(
        malformed.status,
        StatusCode::BAD_REQUEST,
        "{}",
        malformed.body
    );

    schema.cleanup().await;
}
