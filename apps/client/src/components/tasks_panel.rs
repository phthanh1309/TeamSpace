//! Project tasks: everyone can plan and update work, only the owner can delete.
//!
//! The panel loads the task list and the project participants together so an
//! assignee can be shown by name. All authorization is enforced by the backend;
//! hiding the delete action for members is a convenience, not the safeguard.

use dioxus::prelude::*;

use crate::api::{self, ApiError, Member, Task, TaskPatch, TaskStatus};
use crate::components::{
    Alert, AlertKind, Button, ButtonVariant, Spinner, TextAreaField, TextField,
};
use crate::format;
use crate::routes::Route;
use crate::state::AppState;

/// Maximum title length accepted by the backend.
const MAX_TASK_TITLE_LENGTH: usize = 200;

/// Maximum description length accepted by the backend.
const MAX_TASK_DESCRIPTION_LENGTH: usize = 2000;

/// Whether the shared form creates a task or edits an existing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Editor {
    Create,
    Edit(i64),
}

/// A validated form submission handed to the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TaskInput {
    title: String,
    description: Option<String>,
    status: TaskStatus,
    assignee_id: Option<i64>,
}

/// Task list with create, edit, status and assignee controls.
#[component]
pub fn TasksPanel(project_id: i64, is_owner: bool) -> Element {
    let state = use_context::<AppState>();
    let mut tasks = use_signal(|| None::<Vec<Task>>);
    let mut members = use_signal(Vec::<Member>::new);
    let mut load_error = use_signal(|| None::<ApiError>);
    let mut reload = use_signal(|| 0u32);

    // `None` shows every status.
    let mut filter = use_signal(|| None::<TaskStatus>);
    let mut editor = use_signal(|| None::<Editor>);
    let mut form_error = use_signal(|| None::<String>);
    let mut form_saving = use_signal(|| false);

    let mut notice = use_signal(|| None::<String>);
    let mut action_error = use_signal(|| None::<String>);
    let mut confirming_delete = use_signal(|| None::<i64>);
    let mut deleting = use_signal(|| false);
    let mut updating_status = use_signal(|| None::<i64>);

    // Refetches on mount and whenever a mutation asks for a reload.
    use_effect(move || {
        let _ = reload();
        let Some(token) = state.token() else {
            tasks.set(None);
            return;
        };

        load_error.set(None);

        spawn(async move {
            match api::list_tasks(&token, project_id).await {
                Ok(list) => tasks.set(Some(list)),
                Err(error) => {
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    load_error.set(Some(error));
                }
            }

            // Members only provide display names and assignee choices, so a
            // failure here must not hide the task list.
            if let Ok(list) = api::list_members(&token, project_id).await {
                members.set(list);
            }
        });
    });

    let submit = EventHandler::new(move |input: TaskInput| {
        if form_saving() {
            return;
        }
        let Some(target) = editor() else {
            return;
        };

        form_error.set(None);
        form_saving.set(true);

        spawn(async move {
            let Some(token) = state.token() else {
                form_saving.set(false);
                return;
            };

            let result = match target {
                Editor::Create => {
                    api::create_task(
                        &token,
                        project_id,
                        &input.title,
                        input.description.as_deref(),
                        input.assignee_id,
                    )
                    .await
                }
                Editor::Edit(task_id) => {
                    api::update_task(
                        &token,
                        project_id,
                        task_id,
                        &TaskPatch {
                            title: Some(&input.title),
                            description: Some(input.description.as_deref()),
                            status: Some(input.status),
                            assignee_id: Some(input.assignee_id),
                        },
                    )
                    .await
                }
            };

            match result {
                Ok(_) => {
                    notice.set(Some(
                        match target {
                            Editor::Create => "Task created.",
                            Editor::Edit(_) => "Task updated.",
                        }
                        .to_owned(),
                    ));
                    editor.set(None);
                    reload.set(reload() + 1);
                }
                Err(error) => {
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    form_error.set(Some(error.user_message()));
                }
            }

            form_saving.set(false);
        });
    });

    let change_status = EventHandler::new(move |(task_id, status): (i64, TaskStatus)| {
        if updating_status().is_some() {
            return;
        }

        action_error.set(None);
        updating_status.set(Some(task_id));

        spawn(async move {
            let Some(token) = state.token() else {
                updating_status.set(None);
                return;
            };

            match api::update_task(
                &token,
                project_id,
                task_id,
                &TaskPatch {
                    status: Some(status),
                    ..TaskPatch::default()
                },
            )
            .await
            {
                Ok(updated) => {
                    let mut next = tasks();
                    if let Some(list) = next.as_mut() {
                        if let Some(task) = list.iter_mut().find(|task| task.id == updated.id) {
                            *task = updated;
                        }
                    }
                    tasks.set(next);
                }
                Err(error) => {
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    action_error.set(Some(error.user_message()));
                }
            }

            updating_status.set(None);
        });
    });

    let delete = EventHandler::new(move |task_id: i64| {
        if deleting() {
            return;
        }

        action_error.set(None);
        deleting.set(true);

        spawn(async move {
            let Some(token) = state.token() else {
                deleting.set(false);
                return;
            };

            match api::delete_task(&token, project_id, task_id).await {
                Ok(()) => {
                    confirming_delete.set(None);
                    notice.set(Some("Task deleted.".to_owned()));
                    reload.set(reload() + 1);
                }
                Err(error) => {
                    if error.is_unauthorized() {
                        state.sign_out();
                        state.navigate(Route::Login);
                    }
                    action_error.set(Some(error.user_message()));
                }
            }

            deleting.set(false);
        });
    });

    let current = tasks();
    let visible: Vec<Task> = current
        .as_ref()
        .map(|list| {
            list.iter()
                .filter(|task| filter().is_none_or(|status| task.status == status))
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let count_for = |status: TaskStatus| {
        current.as_ref().map_or(0, |list| {
            list.iter().filter(|task| task.status == status).count()
        })
    };
    let total = current.as_ref().map_or(0, Vec::len);

    let assignee_name = |task: &Task| {
        task.assignee_id.and_then(|assignee_id| {
            members()
                .iter()
                .find(|member| member.user_id == assignee_id)
                .map(|member| member.display_name.clone())
        })
    };

    let body = if let Some(error) = load_error() {
        rsx! {
            Alert { kind: AlertKind::Error, message: error.user_message() }
            div { class: "form-actions",
                Button {
                    variant: ButtonVariant::Secondary,
                    onclick: move |_| reload.set(reload() + 1),
                    "Try again"
                }
            }
        }
    } else {
        match tasks() {
            None => rsx! {
                Spinner { label: "Loading tasks…".to_string() }
            },
            Some(list) if list.is_empty() => rsx! {
                div { class: "task-empty",
                    p { class: "section-hint",
                        "No tasks yet. Break the work into small, assignable steps."
                    }
                    Button {
                        variant: ButtonVariant::Secondary,
                        onclick: move |_| {
                            form_error.set(None);
                            editor.set(Some(Editor::Create));
                        },
                        "Add the first task"
                    }
                }
            },
            Some(_) if visible.is_empty() => rsx! {
                p { class: "section-hint", "No tasks match this filter." }
            },
            Some(_) => rsx! {
                div { class: "task-list",
                    for task in visible {
                        if editor() == Some(Editor::Edit(task.id)) {
                            TaskForm {
                                key: "edit-{task.id}",
                                initial: Some(task.clone()),
                                members: members(),
                                saving: form_saving(),
                                error: form_error(),
                                on_submit: submit,
                                on_cancel: move |_| {
                                    form_error.set(None);
                                    editor.set(None);
                                },
                            }
                        } else {
                            TaskRow {
                                key: "{task.id}",
                                assignee: assignee_name(&task),
                                confirming: confirming_delete() == Some(task.id),
                                is_owner,
                                status_busy: updating_status() == Some(task.id),
                                busy: deleting(),
                                task: task.clone(),
                                on_edit: move |task_id| {
                                    action_error.set(None);
                                    form_error.set(None);
                                    editor.set(Some(Editor::Edit(task_id)));
                                },
                                on_status_change: change_status,
                                on_ask_delete: move |task_id| {
                                    action_error.set(None);
                                    confirming_delete.set(Some(task_id));
                                },
                                on_cancel_delete: move |_| confirming_delete.set(None),
                                on_confirm_delete: delete,
                            }
                        }
                    }
                }
            },
        }
    };

    rsx! {
        section { class: "detail-card tasks-card",
            div { class: "tasks-head",
                div { class: "tasks-head-text",
                    h2 { class: "section-title", "Tasks" }
                    p { class: "section-hint",
                        "Plan the work, assign it, and move it forward."
                    }
                }
                Button {
                    variant: ButtonVariant::Secondary,
                    onclick: move |_| {
                        form_error.set(None);
                        action_error.set(None);
                        if editor() == Some(Editor::Create) {
                            editor.set(None);
                        } else {
                            editor.set(Some(Editor::Create));
                        }
                    },
                    if editor() == Some(Editor::Create) { "Close" } else { "New task" }
                }
            }

            if let Some(message) = notice() {
                Alert { kind: AlertKind::Success, message }
            }
            if let Some(message) = action_error() {
                Alert { kind: AlertKind::Error, message }
            }

            if editor() == Some(Editor::Create) {
                TaskForm {
                    initial: None,
                    members: members(),
                    saving: form_saving(),
                    error: form_error(),
                    on_submit: submit,
                    on_cancel: move |_| {
                        form_error.set(None);
                        editor.set(None);
                    },
                }
            }

            if current.as_ref().is_some_and(|list| !list.is_empty()) {
                div { class: "task-filters", role: "group", aria_label: "Filter tasks by status",
                    button {
                        class: if filter().is_none() { "task-filter task-filter-active" } else { "task-filter" },
                        r#type: "button",
                        aria_pressed: "{filter().is_none()}",
                        onclick: move |_| filter.set(None),
                        "All ({total})"
                    }
                    for status in TaskStatus::ALL {
                        button {
                            key: "{status.as_str()}",
                            class: if filter() == Some(status) { "task-filter task-filter-active" } else { "task-filter" },
                            r#type: "button",
                            aria_pressed: "{filter() == Some(status)}",
                            onclick: move |_| filter.set(Some(status)),
                            "{status.label()} ({count_for(status)})"
                        }
                    }
                }
            }

            {body}
        }
    }
}

#[component]
fn TaskRow(
    task: Task,
    assignee: Option<String>,
    is_owner: bool,
    confirming: bool,
    busy: bool,
    status_busy: bool,
    on_edit: EventHandler<i64>,
    on_status_change: EventHandler<(i64, TaskStatus)>,
    on_ask_delete: EventHandler<i64>,
    on_cancel_delete: EventHandler<()>,
    on_confirm_delete: EventHandler<i64>,
) -> Element {
    let task_id = task.id;
    let title = task.title.clone();
    let description = task
        .description
        .clone()
        .unwrap_or_else(|| "No description yet.".to_owned());
    let updated = format::short_date(&task.updated_at);
    let assignee = match assignee {
        Some(name) => format!("Assigned to {name}"),
        None => "Unassigned".to_owned(),
    };
    let status_class = task.status.css_class();

    rsx! {
        article { class: "task-row",
            div { class: "task-main",
                div { class: "task-line",
                    span { class: "{status_class}", "{task.status.label()}" }
                    h3 { class: "task-title", "{task.title}" }
                }
                p { class: "task-description", "{description}" }
                div { class: "task-meta",
                    span { class: "task-assignee", "{assignee}" }
                    span { class: "task-updated", "Updated {updated}" }
                }
            }
            div { class: "task-actions",
                label { class: "task-status-field",
                    span { class: "task-status-label", "Status" }
                    select {
                        class: "task-select",
                        value: "{task.status.as_str()}",
                        disabled: status_busy,
                        aria_label: "Change status for {task.title}",
                        onchange: move |event| {
                            if let Some(status) = TaskStatus::from_value(&event.value()) {
                                on_status_change.call((task_id, status));
                            }
                        },
                        for status in TaskStatus::ALL {
                            option {
                                key: "{status.as_str()}",
                                value: "{status.as_str()}",
                                "{status.label()}"
                            }
                        }
                    }
                }
                div { class: "task-buttons",
                    Button {
                        variant: ButtonVariant::Secondary,
                        onclick: move |_| on_edit.call(task_id),
                        "Edit"
                    }
                    if is_owner {
                        if confirming {
                            Button {
                                variant: ButtonVariant::Danger,
                                loading: busy,
                                onclick: move |_| on_confirm_delete.call(task_id),
                                if busy { "Deleting…" } else { "Delete task" }
                            }
                            Button {
                                variant: ButtonVariant::Ghost,
                                onclick: move |_| on_cancel_delete.call(()),
                                "Cancel"
                            }
                        } else {
                            button {
                                class: "link-danger",
                                r#type: "button",
                                onclick: move |_| on_ask_delete.call(task_id),
                                "Delete"
                            }
                        }
                    }
                }
            }
            if confirming {
                p { class: "task-confirm-hint",
                    "Deleting \"{title}\" cannot be undone."
                }
            }
        }
    }
}

#[component]
fn TaskForm(
    initial: Option<Task>,
    members: Vec<Member>,
    saving: bool,
    error: Option<String>,
    on_submit: EventHandler<TaskInput>,
    on_cancel: EventHandler<()>,
) -> Element {
    let mut title = use_signal(|| {
        initial
            .as_ref()
            .map(|task| task.title.clone())
            .unwrap_or_default()
    });
    let mut description = use_signal(|| {
        initial
            .as_ref()
            .and_then(|task| task.description.clone())
            .unwrap_or_default()
    });
    let mut status = use_signal(|| {
        initial
            .as_ref()
            .map(|task| task.status)
            .unwrap_or(TaskStatus::Todo)
    });
    let mut assignee = use_signal(|| {
        initial
            .as_ref()
            .and_then(|task| task.assignee_id)
            .map(|assignee_id| assignee_id.to_string())
            .unwrap_or_default()
    });
    let mut title_error = use_signal(|| None::<String>);
    let mut description_error = use_signal(|| None::<String>);

    let editing = initial.is_some();

    let mut submit = move || {
        if saving {
            return;
        }

        let title_value = title().trim().to_owned();
        let description_value = description().trim().to_owned();
        title_error.set(None);
        description_error.set(None);

        let mut invalid = false;
        if title_value.is_empty() {
            title_error.set(Some("Give the task a title.".to_owned()));
            invalid = true;
        } else if title_value.chars().count() > MAX_TASK_TITLE_LENGTH {
            title_error.set(Some(
                "Keep the title to 200 characters or fewer.".to_owned(),
            ));
            invalid = true;
        }
        if description_value.chars().count() > MAX_TASK_DESCRIPTION_LENGTH {
            description_error.set(Some(
                "Keep the description to 2000 characters or fewer.".to_owned(),
            ));
            invalid = true;
        }
        if invalid {
            return;
        }

        on_submit.call(TaskInput {
            title: title_value,
            description: (!description_value.is_empty()).then_some(description_value),
            status: status(),
            assignee_id: assignee().parse::<i64>().ok(),
        });
    };

    rsx! {
        div { class: "task-form",
            h3 { class: "task-form-title",
                if editing { "Edit task" } else { "New task" }
            }
            if let Some(message) = error {
                Alert { kind: AlertKind::Error, message }
            }
            TextField {
                label: "Title".to_string(),
                value: title(),
                oninput: move |value| title.set(value),
                placeholder: "What needs to be done?".to_string(),
                error: title_error(),
            }
            TextAreaField {
                label: "Description".to_string(),
                value: description(),
                oninput: move |value| description.set(value),
                placeholder: "Add any context the assignee needs.".to_string(),
                hint: Some("Optional. Leave blank to remove it.".to_string()),
                error: description_error(),
            }
            div { class: "task-form-row",
                label { class: "field",
                    span { class: "field-label", "Status" }
                    select {
                        class: "field-input",
                        value: "{status().as_str()}",
                        onchange: move |event| {
                            if let Some(parsed) = TaskStatus::from_value(&event.value()) {
                                status.set(parsed);
                            }
                        },
                        for option in TaskStatus::ALL {
                            option {
                                key: "{option.as_str()}",
                                value: "{option.as_str()}",
                                "{option.label()}"
                            }
                        }
                    }
                }
                label { class: "field",
                    span { class: "field-label", "Assignee" }
                    select {
                        class: "field-input",
                        value: "{assignee()}",
                        onchange: move |event| assignee.set(event.value()),
                        option { value: "", "Unassigned" }
                        for member in members.iter().cloned() {
                            option {
                                key: "{member.user_id}",
                                value: "{member.user_id}",
                                "{member.display_name} ({member.role.label()})"
                            }
                        }
                    }
                }
            }
            div { class: "form-actions",
                Button {
                    loading: saving,
                    onclick: move |_| submit(),
                    if saving {
                        if editing { "Saving…" } else { "Creating…" }
                    } else if editing {
                        "Save changes"
                    } else {
                        "Create task"
                    }
                }
                Button {
                    variant: ButtonVariant::Ghost,
                    onclick: move |_| on_cancel.call(()),
                    "Cancel"
                }
            }
        }
    }
}
