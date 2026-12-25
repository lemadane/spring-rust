use spring_rust_config::Config;
use spring_rust_web::{
    Application, Services,
    axum::{Router, routing::get},
};
use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{Notify, oneshot},
    time::{Duration, timeout},
};

#[tokio::test]
async fn startup_order_and_cleanup_reverse_order_on_failure() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let a = events.clone();
    let b = events.clone();
    let c = events.clone();
    let d = events.clone();
    let app = Application::new()
        .config(Config::default())
        .on_startup(move |_| async move {
            a.lock().unwrap().push(1);
            Ok(())
        })
        .on_startup(move |_| async move {
            b.lock().unwrap().push(2);
            Err("startup failed".into())
        })
        .on_shutdown(move |_| async move {
            c.lock().unwrap().push(3);
            Ok(())
        })
        .on_shutdown(move |_| async move {
            d.lock().unwrap().push(4);
            Err("cleanup failed".into())
        })
        .build()
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let result = app.serve(listener, std::future::pending()).await;
    assert_eq!(result.unwrap_err().to_string(), "startup failed");
    assert_eq!(*events.lock().unwrap(), [1, 2, 4, 3]);
}
#[tokio::test]
async fn shutdown_drains_a_real_in_flight_request_before_cleanup() {
    timeout(Duration::from_secs(5), async {
        let entered = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let a = entered.clone();
        let b = release.clone();
        let router = Router::new().route(
            "/slow",
            get(move || {
                let entered = a.clone();
                let release = b.clone();
                async move {
                    entered.notify_one();
                    release.notified().await;
                    "completed"
                }
            }),
        );
        let cleaned = Arc::new(Mutex::new(false));
        let cleanup = cleaned.clone();
        let (signal, receiver) = oneshot::channel();
        let app = Application::new()
            .config(Config::default())
            .router(router)
            .on_shutdown(move |_| async move {
                *cleanup.lock().unwrap() = true;
                Ok(())
            })
            .build()
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(app.serve(listener, async {
            receiver.await.unwrap();
        }));
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream
            .write_all(b"GET /slow HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        entered.notified().await;
        signal.send(()).unwrap();
        assert!(!*cleaned.lock().unwrap());
        release.notify_one();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(response.ends_with("completed"));
        task.await.unwrap().unwrap();
        assert!(*cleaned.lock().unwrap());
    })
    .await
    .unwrap();
}
#[tokio::test]
async fn shutdown_failures_are_returned_and_remaining_hooks_run() {
    let cleaned = Arc::new(Mutex::new(false));
    let captured = cleaned.clone();
    let app = Application::new()
        .config(Config::default())
        .on_shutdown(move |_| async move {
            *captured.lock().unwrap() = true;
            Ok(())
        })
        .on_shutdown(|_| async { Err("cleanup failed".into()) })
        .build()
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    assert_eq!(
        app.serve(listener, async {}).await.unwrap_err().to_string(),
        "cleanup failed"
    );
    assert!(*cleaned.lock().unwrap());
}
#[test]
fn explicit_requirements_fail_early_and_config_is_available() {
    assert!(
        Application::new()
            .config(Config::default())
            .require::<String>()
            .build()
            .is_err()
    );
    let app = Application::new()
        .config(Config::default())
        .services(Services::new())
        .build()
        .unwrap();
    assert_eq!(
        app.context()
            .get::<Config>()
            .unwrap()
            .settings()
            .server
            .port,
        8080
    );
}
#[cfg(feature = "actuator")]
#[tokio::test]
async fn readiness_tracks_serving_and_shutdown() {
    let health = spring_rust_web::Health::new();
    let hook_health = health.clone();
    let (started, ready) = oneshot::channel();
    let (stop, signal) = oneshot::channel();
    let app = Application::new()
        .config(Config::default())
        .health(health.clone())
        .on_startup(move |_| async move {
            assert!(!hook_health.is_ready());
            started.send(()).unwrap();
            Ok(())
        })
        .build()
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let task = tokio::spawn(app.serve(listener, async {
        signal.await.unwrap();
    }));
    ready.await.unwrap();
    timeout(Duration::from_secs(2), async {
        while !health.is_ready() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert!(!health.is_ready());
}
