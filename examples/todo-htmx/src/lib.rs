//! A local, in-memory todo example: Spring Rust controllers, RSSR views and HTMX.
mod store;
mod views;

use serde::Deserialize;
use spring_rust::{
    axum::{
        Form,
        extract::DefaultBodyLimit,
        response::{Html, Redirect, Response},
    },
    prelude::*,
};
use store::{Change, Problem, TodoStore};

/// Each application owns a fresh list; no global state or database is required.
pub fn application(config: Config) -> Result<Application> {
    let mut services = Services::new();
    services.singleton(TodoStore::default())?;
    Ok(Application::new()
        .config(config)
        .services(services)
        .require::<TodoStore>()
        .router(TodoController::router().layer(DefaultBodyLimit::max(16 * 1024))))
}

#[derive(Deserialize)]
struct TitleForm {
    #[serde(default)]
    title: String,
}

struct TodoController;
#[rest_controller("/")]
impl TodoController {
    #[get("/")]
    async fn index(store: Inject<TodoStore>, headers: HeaderMap) -> Response {
        render(&store, &headers, StatusCode::OK, None, "")
    }

    #[get("/todos")]
    async fn list(store: Inject<TodoStore>, headers: HeaderMap) -> Response {
        render(&store, &headers, StatusCode::OK, None, "")
    }

    #[post("/todos")]
    async fn add(
        store: Inject<TodoStore>,
        headers: HeaderMap,
        Form(form): Form<TitleForm>,
    ) -> Response {
        change(&store, &headers, Change::Add(form.title))
    }

    #[post("/todos/{id}/toggle")]
    async fn toggle(store: Inject<TodoStore>, Path(id): Path<u64>, headers: HeaderMap) -> Response {
        change(&store, &headers, Change::Toggle(id))
    }

    #[post("/todos/{id}/edit")]
    async fn edit(
        store: Inject<TodoStore>,
        Path(id): Path<u64>,
        headers: HeaderMap,
        Form(form): Form<TitleForm>,
    ) -> Response {
        change(&store, &headers, Change::Rename(id, form.title))
    }

    #[post("/todos/{id}/delete")]
    async fn delete(store: Inject<TodoStore>, Path(id): Path<u64>, headers: HeaderMap) -> Response {
        change(&store, &headers, Change::Delete(id))
    }

    #[get("/static/app.css")]
    async fn css() -> impl IntoResponse {
        (
            [("content-type", "text/css; charset=utf-8")],
            include_str!("../static/app.css"),
        )
    }

    #[get("/static/htmx-2.0.11.min.js")]
    async fn htmx() -> impl IntoResponse {
        (
            [("content-type", "text/javascript; charset=utf-8")],
            include_str!("../static/htmx-2.0.11.min.js"),
        )
    }
}

fn is_htmx(headers: &HeaderMap) -> bool {
    headers
        .get("hx-request")
        .is_some_and(|value| value == "true")
        && headers
            .get("hx-history-restore-request")
            .is_none_or(|value| value != "true")
}

fn change(store: &TodoStore, headers: &HeaderMap, action: Change) -> Response {
    let draft = match &action {
        Change::Add(value) => value.clone(),
        _ => String::new(),
    };
    match store.apply(action) {
        Ok(()) if !is_htmx(headers) => Redirect::to("/todos").into_response(),
        Ok(()) => render(store, headers, StatusCode::OK, None, ""),
        Err(Problem::InvalidTitle) => render(
            store,
            headers,
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("Please enter a task between 1 and 200 characters."),
            &draft,
        ),
        Err(Problem::NotFound) => render(
            store,
            headers,
            StatusCode::NOT_FOUND,
            Some("That task no longer exists. Your list has been refreshed."),
            "",
        ),
        Err(Problem::Unavailable) => unavailable(),
    }
}

fn render(
    store: &TodoStore,
    headers: &HeaderMap,
    status: StatusCode,
    error: Option<&str>,
    draft: &str,
) -> Response {
    let Ok(todos) = store.snapshot() else {
        return unavailable();
    };
    let html = if is_htmx(headers) {
        views::board(&todos, error, draft)
    } else {
        views::page(&todos, error, draft)
    };
    match html {
        Ok(html) => (
            status,
            [
                ("vary", "HX-Request, HX-History-Restore-Request"),
                ("cache-control", "no-store"),
            ],
            Html(html.0),
        )
            .into_response(),
        Err(_) => unavailable(),
    }
}

fn unavailable() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "The todo list is temporarily unavailable.",
    )
        .into_response()
}
