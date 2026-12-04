//! Independent project-scoped discussion hub.

use dioxus::html::{ScrollBehavior, geometry::PixelsVector2D};
use dioxus::prelude::*;
use std::{cell::RefCell, rc::Rc};

use crate::api::{self, ApiError, DiscussionMessage, Project};
use crate::components::{Alert, AlertKind, Button, ButtonVariant, Spinner};
use crate::format;
use crate::routes::Route;
use crate::state::AppState;

const MAX_MESSAGE_LENGTH: usize = 2000;
const LOAD_OLDER_THRESHOLD: f64 = 72.0;

#[derive(Clone, Copy)]
struct ScrollRestore {
    height: f64,
    top: f64,
}

fn initials(name: &str) -> String {
    name.chars()
        .next()
        .map(|character| character.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned())
}

#[component]
pub fn DiscussionHubPage() -> Element {
    let state = use_context::<AppState>();
    let mut projects = use_signal(|| None::<Vec<Project>>);
    let mut projects_error = use_signal(|| None::<ApiError>);
    let mut messages = use_signal(|| None::<Vec<DiscussionMessage>>);
    let mut next_cursor = use_signal(|| None::<String>);
    let mut messages_error = use_signal(|| None::<ApiError>);
    let mut loading_older = use_signal(|| false);
    let mut send_error = use_signal(|| None::<String>);
    let mut content = use_signal(String::new);
    let mut sending = use_signal(|| false);
    let mut scroll_element = use_signal(|| None::<Rc<MountedData>>);
    let pending_scroll_restore = use_signal(|| Rc::new(RefCell::new(None::<ScrollRestore>)))();

    let clear_pending_scroll_restore = pending_scroll_restore.clone();
    use_effect(move || {
        let Some(token) = state.token() else {
            projects.set(None);
            return;
        };
        projects.set(None);
        projects_error.set(None);
        spawn(async move {
            match api::list_projects(&token).await {
                Ok(items) => projects.set(Some(items)),
                Err(error) => {
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    projects_error.set(Some(error));
                }
            }
        });
    });

    use_effect(move || {
        let available = projects();
        let selected_id = match (state.route)() {
            Route::Discussion { project_id } => project_id,
            _ => None,
        };
        let Some(available) = available else { return };
        let Some(first_project) = available.first() else {
            messages.set(Some(Vec::new()));
            next_cursor.set(None);
            return;
        };
        let project_id = match selected_id {
            Some(id) if available.iter().any(|project| project.id == id) => id,
            _ => {
                state.navigate(Route::Discussion {
                    project_id: Some(first_project.id),
                });
                return;
            }
        };
        let Some(token) = state.token() else { return };

        messages.set(None);
        next_cursor.set(None);
        messages_error.set(None);
        send_error.set(None);
        loading_older.set(false);
        sending.set(false);
        content.set(String::new());
        *clear_pending_scroll_restore.borrow_mut() = None;
        spawn(async move {
            match api::list_discussion_messages_page(&token, project_id, None).await {
                Ok(page) => {
                    if !matches!((state.route)(), Route::Discussion { project_id: Some(id) } if id == project_id)
                    {
                        return;
                    }
                    messages.set(Some(page.messages));
                    next_cursor.set(page.next_cursor);
                }
                Err(error) => {
                    if !matches!((state.route)(), Route::Discussion { project_id: Some(id) } if id == project_id)
                    {
                        return;
                    }
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    messages_error.set(Some(error));
                }
            }
        });
    });

    // On the initial page and after sending, show the newest content. When an
    // older page is prepended, compensate for the added scroll height so the
    // previously visible content stays in place.
    let consume_pending_scroll_restore = pending_scroll_restore.clone();
    use_effect(move || {
        let message_count = messages().as_ref().map_or(0, Vec::len);
        if message_count == 0 {
            return;
        }
        let restore = consume_pending_scroll_restore.borrow_mut().take();
        spawn(async move {
            if let Some(element) = scroll_element.read().as_ref() {
                if let Ok(size) = element.get_scroll_size().await {
                    let y = restore.map_or(size.height, |previous| {
                        previous.top + (size.height - previous.height)
                    });
                    let _ = element
                        .scroll(PixelsVector2D::new(0.0, y), ScrollBehavior::Instant)
                        .await;
                }
            }
        });
    });

    let selected_id = match (state.route)() {
        Route::Discussion { project_id } => project_id,
        _ => None,
    };
    let available_projects = projects();
    let selected_project = available_projects
        .as_ref()
        .and_then(|items| selected_id.and_then(|id| items.iter().find(|item| item.id == id)))
        .cloned();
    let current_user_id = state.user().map(|user| user.id);

    let older_project = selected_project.clone();
    let load_older = Rc::new(RefCell::new(move |scroll_top: f64| {
        if scroll_top > LOAD_OLDER_THRESHOLD || loading_older() {
            return;
        }
        let (Some(project), Some(cursor), Some(token)) =
            (older_project.clone(), next_cursor(), state.token())
        else {
            return;
        };

        loading_older.set(true);
        let pending_restore = pending_scroll_restore.clone();
        spawn(async move {
            let previous_position = if let Some(element) = scroll_element.read().as_ref() {
                let old_offset = element.get_scroll_offset().await.ok();
                let old_size = element.get_scroll_size().await.ok();
                old_offset
                    .zip(old_size)
                    .map(|(offset, size)| ScrollRestore {
                        height: size.height,
                        top: offset.y,
                    })
            } else {
                None
            };

            match api::list_discussion_messages_page(&token, project.id, Some(&cursor)).await {
                Ok(page) => {
                    if !matches!((state.route)(), Route::Discussion { project_id: Some(id) } if id == project.id)
                    {
                        return;
                    }
                    if let Some(previous) = previous_position {
                        *pending_restore.borrow_mut() = Some(previous);
                    }
                    let existing = messages().unwrap_or_default();
                    let mut combined = page.messages;
                    combined.extend(existing);
                    messages.set(Some(combined));
                    next_cursor.set(page.next_cursor);
                }
                Err(error) => {
                    if !matches!((state.route)(), Route::Discussion { project_id: Some(id) } if id == project.id)
                    {
                        return;
                    }
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    messages_error.set(Some(error));
                }
            }
            loading_older.set(false);
        });
    }));
    let load_older_on_scroll = load_older.clone();
    let load_older_from_button = load_older.clone();

    let send_project = selected_project.clone();
    let send = move |_| {
        let trimmed = content().trim().to_owned();
        if sending() || trimmed.is_empty() || trimmed.chars().count() > MAX_MESSAGE_LENGTH {
            return;
        }
        let (Some(project), Some(token)) = (send_project.clone(), state.token()) else {
            return;
        };
        sending.set(true);
        send_error.set(None);
        spawn(async move {
            match api::create_discussion_message(&token, project.id, &trimmed).await {
                Ok(message) => {
                    if !matches!((state.route)(), Route::Discussion { project_id: Some(id) } if id == project.id)
                    {
                        return;
                    }
                    let mut updated = messages().unwrap_or_default();
                    updated.push(message);
                    messages.set(Some(updated));
                    content.set(String::new());
                }
                Err(error) => {
                    if !matches!((state.route)(), Route::Discussion { project_id: Some(id) } if id == project.id)
                    {
                        return;
                    }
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
    let can_send = !content().trim().is_empty()
        && content().trim().chars().count() <= MAX_MESSAGE_LENGTH
        && !sending();

    rsx! {
        section { class: "discussion-hub",
            aside { class: "conversation-sidebar",
                div { class: "conversation-sidebar-head",
                    span { class: "eyebrow", "TEAMSPACE" }
                    h1 { "Discussions" }
                    p { "Project conversations" }
                }
                if projects().is_none() && projects_error().is_none() {
                    Spinner { label: "Loading projects…".to_string() }
                } else if let Some(error) = projects_error() {
                    Alert { kind: AlertKind::Error, message: error.user_message() }
                } else if let Some(items) = available_projects {
                    if items.is_empty() {
                        div { class: "conversation-empty-list",
                            p { "No project conversations yet." }
                            span { "Create a project or join one to start talking." }
                        }
                    } else {
                        nav { class: "conversation-list", "aria-label": "Project conversations",
                            for project in items {
                                button {
                                    key: "{project.id}",
                                    class: if Some(project.id) == selected_id { "conversation-item conversation-item-active" } else { "conversation-item" },
                                    onclick: move |_| state.navigate(Route::Discussion { project_id: Some(project.id) }),
                                    span { class: "conversation-project-avatar", "{initials(&project.name)}" }
                                    span { class: "conversation-item-copy",
                                        strong { "{project.name}" }
                                        span { "Project conversation" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            section { class: "discussion-chat-pane",
                if let Some(project) = selected_project {
                    header { class: "chat-header",
                        span { class: "conversation-project-avatar chat-project-avatar", "{initials(&project.name)}" }
                        div {
                            h2 { "{project.name}" }
                            p { "Project conversation" }
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            onclick: move |_| state.navigate(Route::Project { id: project.id }),
                            "View project"
                        }
                    }
                    if let Some(error) = messages_error() {
                        div { class: "chat-error", Alert { kind: AlertKind::Error, message: error.user_message() } }
                    } else if messages().is_none() {
                        div { class: "chat-loading", Spinner { label: "Loading messages…".to_string() } }
                    } else if let Some(items) = messages() {
                        div {
                            class: "chat-history",
                            onmounted: move |event| {
                                let element = event.data;
                                scroll_element.set(Some(element.clone()));
                                spawn(async move {
                                    if let Ok(size) = element.get_scroll_size().await {
                                        let _ = element.scroll(
                                            PixelsVector2D::new(0.0, size.height),
                                            ScrollBehavior::Instant,
                                        ).await;
                                    }
                                });
                            },
                            onscroll: move |event| (load_older_on_scroll.borrow_mut())(event.data.scroll_top()),
                            if next_cursor().is_some() {
                                button {
                                    class: "load-older-button",
                                    disabled: loading_older(),
                                    onclick: move |_| (load_older_from_button.borrow_mut())(0.0),
                                    if loading_older() { "Loading earlier messages…" } else { "Load earlier messages" }
                                }
                            }
                            if items.is_empty() {
                                div { class: "chat-empty",
                                    span { class: "chat-empty-mark", "✦" }
                                    h3 { "Start the conversation" }
                                    p { "Share an update or question with this project team." }
                                }
                            } else {
                                for message in items {
                                    {
                                        let is_mine = Some(message.author_id) == current_user_id;
                                        let initial = initials(&message.author_name);
                                        rsx! {
                                            article {
                                                key: "{message.id}",
                                                class: if is_mine { "chat-line chat-line-own" } else { "chat-line" },
                                                span { class: if is_mine { "chat-avatar chat-avatar-own" } else { "chat-avatar" }, "{initial}" }
                                                div { class: "chat-message-body",
                                                    div { class: "chat-message-meta",
                                                        strong { if is_mine { "You" } else { "{message.author_name}" } }
                                                        time { "{format::message_time(&message.created_at)}" }
                                                    }
                                                    p { class: "chat-bubble", "{message.content}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Some(error) = send_error() {
                        div { class: "chat-send-error", Alert { kind: AlertKind::Error, message: error } }
                    }
                    div { class: "chat-composer",
                        textarea {
                            class: "field-input field-textarea chat-input",
                            rows: "3",
                            maxlength: "2000",
                            value: "{content()}",
                            placeholder: "Write a message to your project…",
                            disabled: sending() || messages().is_none() || messages_error().is_some(),
                            oninput: move |event| content.set(event.value()),
                        }
                        div { class: "chat-composer-footer",
                            span { class: "discussion-counter", "{content().trim().chars().count()} / 2000" }
                            Button {
                                loading: sending(),
                                disabled: !can_send,
                                onclick: send,
                                if sending() { "Sending…" } else { "Send message" }
                            }
                        }
                    }
                } else if projects().is_none() && projects_error().is_none() {
                    div { class: "chat-loading", Spinner { label: "Loading conversations…".to_string() } }
                } else if projects_error().is_none() {
                    div { class: "chat-empty chat-empty-no-project",
                        span { class: "chat-empty-mark", "✦" }
                        h3 { "No conversation selected" }
                        p { "Choose a project conversation from the list." }
                    }
                }
            }
        }
    }
}
