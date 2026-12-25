#![cfg(all(feature = "web", feature = "macros"))]
use serde::{Deserialize, Serialize};
use spring_rust::{
    axum::{
        body::{Body, to_bytes},
        http::Request,
    },
    prelude::*,
};
use tower::ServiceExt;
struct Greeting(String);
struct Api;
#[derive(Deserialize)]
struct Options {
    suffix: String,
}
#[derive(Deserialize, Serialize)]
struct Message {
    text: String,
}
#[rest_controller("/api")]
impl Api {
    #[get("/hello/{name}")]
    async fn hello(
        service: Inject<Greeting>,
        Path(name): Path<String>,
        Query(options): Query<Options>,
        headers: HeaderMap,
    ) -> String {
        format!(
            "{} {name}{} {}",
            service.0.0,
            options.suffix,
            headers.get("x-example").unwrap().to_str().unwrap()
        )
    }
    #[post("/messages")]
    async fn post(Json(message): Json<Message>) -> impl IntoResponse {
        (StatusCode::CREATED, [("x-created", "yes")], Json(message))
    }
    #[put("/item")]
    async fn put() -> &'static str {
        "put"
    }
    #[patch("/item")]
    async fn patch() -> &'static str {
        "patch"
    }
    #[delete("/item")]
    async fn delete() -> StatusCode {
        StatusCode::NO_CONTENT
    }
    #[head("/head")]
    async fn head() -> StatusCode {
        StatusCode::OK
    }
    #[options("/item")]
    async fn options() -> StatusCode {
        StatusCode::NO_CONTENT
    }
}
fn app() -> spring_rust::axum::Router {
    let mut services = Services::new();
    services.singleton(Greeting("Hello".into())).unwrap();
    Application::new()
        .config(Config::default())
        .services(services)
        .controller::<Api>()
        .build()
        .unwrap()
        .router()
}
#[test]
fn missing_dependency_fails_during_build() {
    let error = Application::new()
        .config(Config::default())
        .controller::<Api>()
        .build()
        .err()
        .unwrap();
    assert!(error.to_string().contains("Greeting"));
}
#[tokio::test]
async fn extracts_path_query_headers_and_typed_service() {
    let response = app()
        .oneshot(
            Request::builder()
                .uri("/api/hello/Rust?suffix=%21")
                .header("x-example", "header")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(response.into_body(), 1024).await.unwrap(),
        "Hello Rust! header"
    );
}
#[tokio::test]
async fn json_custom_status_headers_and_rejections() {
    for (body, content_type, status) in [
        (r#"{"text":"hello"}"#, "application/json", 201),
        ("invalid", "application/json", 400),
        (r#"{"text":"hello"}"#, "text/plain", 415),
    ] {
        let response = app()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/messages")
                    .header("content-type", content_type)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), status);
        if status == 201 {
            assert_eq!(response.headers()["x-created"], "yes");
            assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), body);
        }
    }
}
#[tokio::test]
async fn methods_and_unknown_routes() {
    for (method, path, status) in [
        ("PUT", "/api/item", 200),
        ("PATCH", "/api/item", 200),
        ("DELETE", "/api/item", 204),
        ("OPTIONS", "/api/item", 204),
        ("HEAD", "/api/head", 200),
        ("GET", "/api/item", 405),
        ("GET", "/absent", 404),
    ] {
        let response = app()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), status);
    }
}
#[tokio::test]
async fn manual_router_needs_no_controller_macro() {
    let router = Router::new().route(
        "/manual",
        spring_rust::axum::routing::get(|| async { "manual" }),
    );
    let app = Application::new()
        .config(Config::default())
        .router(router)
        .build()
        .unwrap();
    let response = app
        .router()
        .oneshot(
            Request::builder()
                .uri("/manual")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        to_bytes(response.into_body(), 1024).await.unwrap(),
        "manual"
    );
}

#[tokio::test]
async fn request_ids_are_propagated_or_replaced_when_invalid() {
    for id in [None, Some("upstream-123"), Some("invalid id"), Some("")] {
        let mut builder = Request::builder().uri("/absent");
        if let Some(id) = id {
            builder = builder.header("x-request-id", id);
        }
        let response = app()
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let actual = response.headers()["x-request-id"].to_str().unwrap();
        if id == Some("upstream-123") {
            assert_eq!(actual, "upstream-123");
        } else {
            assert_eq!(actual.len(), 36);
        }
    }
}
