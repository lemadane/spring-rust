//! Opt-in aggregate health probes. Full Spring Boot Actuator parity is not claimed.
use axum::{Json, Router, http::StatusCode, routing::get};
use serde::Serialize;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

type Check = Arc<dyn Fn() -> bool + Send + Sync>;
/// Checks must be quick, nonblocking reads of cached dependency health.
#[derive(Clone, Default)]
pub struct Health {
    ready: Arc<AtomicBool>,
    checks: Vec<Check>,
}
impl Health {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn check(mut self, check: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        self.checks.push(Arc::new(check));
        self
    }
    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::Release);
    }
    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }
    fn healthy(&self) -> bool {
        self.is_ready() && self.checks.iter().all(|check| check())
    }
    pub fn router<S: Clone + Send + Sync + 'static>(&self) -> Router<S> {
        let overall = self.clone();
        let readiness = self.clone();
        Router::new()
            .route(
                "/actuator/health",
                get(move || {
                    let health = overall.clone();
                    async move { response(health.healthy()) }
                }),
            )
            .route(
                "/actuator/health/liveness",
                get(|| async { response(true) }),
            )
            .route(
                "/actuator/health/readiness",
                get(move || {
                    let health = readiness.clone();
                    async move { response(health.healthy()) }
                }),
            )
    }
}
#[derive(Serialize)]
struct Status {
    status: &'static str,
}
fn response(up: bool) -> (StatusCode, Json<Status>) {
    if up {
        (StatusCode::OK, Json(Status { status: "UP" }))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(Status { status: "DOWN" }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;
    #[tokio::test]
    async fn readiness_and_dependency_health_do_not_change_liveness() {
        let dependency = Arc::new(AtomicBool::new(true));
        let captured = dependency.clone();
        let health = Health::new().check(move || captured.load(Ordering::Relaxed));
        let router: Router = health.router();
        for (ready, dependency_up, path, expected) in [
            (false, true, "/actuator/health", 503),
            (false, true, "/actuator/health/liveness", 200),
            (true, true, "/actuator/health/readiness", 200),
            (true, false, "/actuator/health/readiness", 503),
            (true, false, "/actuator/health/liveness", 200),
            (false, true, "/actuator/health/readiness", 503),
        ] {
            health.set_ready(ready);
            dependency.store(dependency_up, Ordering::Relaxed);
            let response = router
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status().as_u16(), expected);
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(
                json,
                serde_json::json!({"status": if expected == 200 { "UP" } else { "DOWN" }})
            );
        }
    }
}
