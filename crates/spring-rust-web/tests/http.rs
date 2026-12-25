use spring_rust_config::Config;
use spring_rust_web::{
    Application, Inject,
    axum::{
        Router,
        body::{Body, to_bytes},
        http::{Request, StatusCode},
        routing::get,
    },
};
use tower::ServiceExt;

struct PrivateServiceName;
#[tokio::test]
async fn unchecked_missing_service_is_a_generic_server_error() {
    let routes = Router::new().route(
        "/",
        get(|_service: Inject<PrivateServiceName>| async { "unused" }),
    );
    let app = Application::new()
        .config(Config::default())
        .router(routes)
        .build()
        .unwrap();
    let response = app
        .router()
        .oneshot(Request::new(Body::empty()))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        to_bytes(response.into_body(), 1024).await.unwrap(),
        "required service is unavailable"
    );
}
#[tokio::test]
async fn health_is_not_exposed_without_explicit_registration() {
    let app = Application::new()
        .config(Config::default())
        .build()
        .unwrap();
    let response = app
        .router()
        .oneshot(
            Request::builder()
                .uri("/actuator/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
