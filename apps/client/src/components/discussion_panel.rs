//! Project discussion history and message composer.

use dioxus::prelude::*;

use crate::api::{self, ApiError, DiscussionMessage};
use crate::components::{Alert, AlertKind, Button, Spinner};
use crate::format;
use crate::routes::Route;
use crate::state::AppState;

const MAX_MESSAGE_LENGTH: usize = 2000;

#[component]
pub fn DiscussionPanel(project_id: i64) -> Element {
    let state = use_context::<AppState>();
    let mut messages = use_signal(|| None::<Vec<DiscussionMessage>>);
    let mut load_error = use_signal(|| None::<ApiError>);
    let mut content = use_signal(String::new);
    let mut sending = use_signal(|| false);
    let mut send_error = use_signal(|| None::<String>);

    use_effect(move || {
        let Some(token) = state.token() else {
            messages.set(None);
            return;
        };
        load_error.set(None);
        messages.set(None);
        spawn(async move {
            match api::list_discussion_messages(&token, project_id).await {
                Ok(list) => messages.set(Some(list)),
                Err(error) => {
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    load_error.set(Some(error));
                }
            }
        });
    });

    let send = move |_| {
        let trimmed = content().trim().to_owned();
        if sending() || trimmed.is_empty() || trimmed.chars().count() > MAX_MESSAGE_LENGTH {
            return;
        }
        let Some(token) = state.token() else { return };
        sending.set(true);
        send_error.set(None);
        spawn(async move {
            match api::create_discussion_message(&token, project_id, &trimmed).await {
                Ok(message) => {
                    let mut next = messages().unwrap_or_default();
                    next.push(message);
                    messages.set(Some(next));
                    content.set(String::new());
                }
                Err(error) => {
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    send_error.set(Some(error.user_message()));
                }
            }
            sending.set(false);
        });
    };

    let is_valid =
        !content().trim().is_empty() && content().trim().chars().count() <= MAX_MESSAGE_LENGTH;

    rsx! {
        section { class: "detail-card discussion-card",
            div { class: "discussion-head",
                div {
                    h2 { class: "section-title", "Discussion" }
                    p { class: "section-hint", "Share updates with everyone on this project." }
                }
                span { class: "discussion-limit", "Latest 50 messages" }
            }
            if let Some(error) = load_error() {
                Alert { kind: AlertKind::Error, message: error.user_message() }
            } else if messages().is_none() {
                Spinner { label: "Loading discussion…".to_string() }
            } else if let Some(items) = messages() {
                if items.is_empty() {
                    div { class: "discussion-empty",
                        span { class: "discussion-empty-mark", "✦" }
                        p { "No messages yet" }
                        span { "Start the conversation with your project team." }
                    }
                } else {
                    div { class: "discussion-list",
                        for message in items {
                            article { class: "discussion-message", key: "{message.id}",
                                div { class: "discussion-message-head",
                                    strong { class: "discussion-author", "{message.author_name}" }
                                    time { class: "discussion-time", "{format::message_time(&message.created_at)}" }
                                }
                                p { class: "discussion-content", "{message.content}" }
                            }
                        }
                    }
                }
            }
            if let Some(error) = send_error() {
                Alert { kind: AlertKind::Error, message: error }
            }
            div { class: "discussion-composer",
                textarea {
                    class: "field-input field-textarea discussion-input",
                    rows: "3",
                    maxlength: "2000",
                    value: "{content()}",
                    placeholder: "Write a message to your team…",
                    disabled: sending(),
                    oninput: move |event| content.set(event.value()),
                }
                div { class: "discussion-composer-footer",
                    span { class: "discussion-counter", "{content().trim().chars().count()} / 2000" }
                    Button {
                        loading: sending(),
                        disabled: !is_valid || sending(),
                        onclick: send,
                        if sending() { "Sending…" } else { "Send message" }
                    }
                }
            }
        }
    }
}
