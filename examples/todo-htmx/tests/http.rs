use spring_rust::{
    axum::{
        Router,
        body::{Body, to_bytes},
        http::{HeaderMap, Request, StatusCode},
    },
    config::Config,
};
use tower::ServiceExt;

fn app() -> Router {
    todo_htmx::application(Config::default())
        .unwrap()
        .build()
        .unwrap()
        .router()
}

async fn request(
    app: &Router,
    method: &str,
    path: &str,
    body: &str,
    htmx: bool,
) -> (StatusCode, HeaderMap, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/x-www-form-urlencoded");
    if htmx {
        request = request.header("hx-request", "true");
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        String::from_utf8(to_bytes(body, 1024 * 1024).await.unwrap().to_vec()).unwrap(),
    )
}

#[tokio::test]
async fn serves_full_pages_fragments_and_local_assets() {
    let app = app();
    let (status, headers, page) = request(&app, "GET", "/", "", false).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    assert_eq!(headers["cache-control"], "no-store");
    assert!(headers["vary"].to_str().unwrap().contains("HX-Request"));
    assert!(page.starts_with("<!doctype html>"));
    assert!(page.contains("A fresh start."));
    assert!(page.contains("hx-post=\"/todos\""));
    assert!(page.contains("src=\"/static/htmx-2.0.11.min.js\""));
    let (_, _, fragment) = request(&app, "GET", "/todos", "", true).await;
    assert!(fragment.starts_with("<section id=\"todo-board\""));
    assert!(!fragment.contains("<html"));
    for (path, mime) in [
        ("/static/app.css", "text/css"),
        ("/static/htmx-2.0.11.min.js", "text/javascript"),
    ] {
        let (status, headers, body) = request(&app, "GET", path, "", false).await;
        assert_eq!(status, StatusCode::OK);
        assert!(headers["content-type"].to_str().unwrap().starts_with(mime));
        assert!(!body.is_empty());
    }
    let response = app
        .oneshot(
            Request::builder()
                .uri("/todos")
                .header("hx-request", "true")
                .header("hx-history-restore-request", "true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        to_bytes(response.into_body(), 100_000)
            .await
            .unwrap()
            .starts_with(b"<!doctype html>")
    );
}

#[tokio::test]
async fn htmx_crud_updates_rows_and_counts_without_redirects() {
    let app = app();
    let (status, headers, body) = request(&app, "POST", "/todos", "title=+Learn+Rust+", true).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!headers.contains_key("location"));
    assert!(body.contains(">Learn Rust</span>"));
    assert!(body.contains("1 to do · 0 done"));
    let (status, _, body) = request(
        &app,
        "POST",
        "/todos/1/edit",
        "title=Ship+the+example",
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Ship the example"));
    assert!(!body.contains("Learn Rust"));
    let (_, _, body) = request(&app, "POST", "/todos/1/toggle", "", true).await;
    assert!(body.contains("class=\"todo completed\""));
    assert!(body.contains("0 to do · 1 done"));
    let (_, _, body) = request(&app, "POST", "/todos/1/toggle", "", true).await;
    assert!(body.contains("1 to do · 0 done"));
    let (_, _, body) = request(&app, "POST", "/todos/1/delete", "", true).await;
    assert!(body.contains("A fresh start."));
    assert!(body.contains("0 to do · 0 done"));
    assert!(!body.contains("Ship the example"));
    let (status, _, body) = request(&app, "POST", "/todos/1/delete", "", true).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("role=\"alert\""));
}

#[tokio::test]
async fn ordinary_forms_redirect_and_each_application_has_its_own_store() {
    let app = app();
    for (path, body) in [
        ("/todos", "title=First"),
        ("/todos/1/edit", "title=Updated"),
        ("/todos/1/toggle", ""),
    ] {
        let (status, headers, _) = request(&app, "POST", path, body, false).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(headers["location"], "/todos");
    }
    let (_, _, page) = request(&app, "GET", "/todos", "", false).await;
    assert!(page.contains("Updated"));
    assert!(page.contains("0 to do · 1 done"));
    let fresh = todo_htmx::application(Config::default())
        .unwrap()
        .build()
        .unwrap()
        .router();
    let (_, _, page) = request(&fresh, "GET", "/todos", "", false).await;
    assert!(page.contains("A fresh start."));
    assert_eq!(
        request(&app, "POST", "/todos/1/delete", "", false).await.0,
        StatusCode::SEE_OTHER
    );
}

#[tokio::test]
async fn invalid_titles_and_missing_tasks_do_not_modify_existing_data() {
    let app = app();
    request(&app, "POST", "/todos", "title=Keep+this", true).await;
    for value in [String::new(), "   ".to_owned(), "a".repeat(201)] {
        let (status, _, body) = request(
            &app,
            "POST",
            "/todos/1/edit",
            &format!("title={value}"),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("Keep this"));
        assert!(body.contains("between 1 and 200 characters"));
    }
    let (status, _, page) = request(&app, "POST", "/todos", "title=+++", false).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(page.starts_with("<!doctype html>"));
    assert!(page.contains("role=\"alert\""));
    for path in ["/todos/999/toggle", "/todos/999/edit", "/todos/999/delete"] {
        assert_eq!(
            request(&app, "POST", path, "title=Missing", true).await.0,
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(
        request(
            &app,
            "POST",
            "/todos",
            &format!("title={}", "a".repeat(20_000)),
            true
        )
        .await
        .0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
}

#[tokio::test]
async fn rssr_escapes_titles_in_text_and_edit_attributes() {
    let app = app();
    let (_, _, body) = request(
        &app,
        "POST",
        "/todos",
        "title=%3Cscript%3Ealert%281%29%3C%2Fscript%3E%26%22",
        true,
    )
    .await;
    assert!(body.contains("&lt;script&gt;alert(1)&lt;/script&gt;&amp;&quot;"));
    assert!(!body.contains("<script>"));
    assert!(body.contains("value=\"&lt;script&gt;alert(1)&lt;/script&gt;&amp;&quot;\""));
}
