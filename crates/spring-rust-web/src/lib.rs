//! Axum integration with explicit application ownership and lifecycle.
pub use axum;
use axum::{
    Router,
    extract::FromRequestParts,
    http::{StatusCode, request::Parts},
};
use spring_rust_config::{Config, ConfigLoader, LogFormat};
pub use spring_rust_core::{Context, Error, Result, Services};
use std::{future::Future, net::SocketAddr, ops::Deref, pin::Pin, sync::Arc};
use tokio::net::TcpListener;
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::{DefaultOnResponse, TraceLayer},
};
use tracing_subscriber::EnvFilter;

/// A controller returns ordinary Axum routes with application context as state.
pub trait Controller {
    fn validate(_context: &Context) -> Result {
        Ok(())
    }
    fn router() -> Router<Context>;
}

/// Explicit handler dependency. A transient registration resolves on each extraction.
pub struct Inject<T>(pub Arc<T>);
impl<T> Deref for Inject<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T: Send + Sync + 'static> FromRequestParts<Context> for Inject<T> {
    type Rejection = (StatusCode, &'static str);
    async fn from_request_parts(
        _parts: &mut Parts,
        context: &Context,
    ) -> std::result::Result<Self, Self::Rejection> {
        context.get::<T>().map(Self).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "required service is unavailable",
            )
        })
    }
}
type Hook = Box<dyn FnOnce(Context) -> Pin<Box<dyn Future<Output = Result> + Send>> + Send>;
type Validator = fn(&Context) -> Result;

/// Builder; registration and validation finish before the listener accepts requests.
pub struct Application {
    config: Option<Config>,
    services: Services,
    router: Router<Context>,
    validators: Vec<Validator>,
    startup: Vec<Hook>,
    shutdown: Vec<Hook>,
    #[cfg(feature = "actuator")]
    health: Option<spring_rust_actuator::Health>,
}
impl Default for Application {
    fn default() -> Self {
        Self::new()
    }
}
impl Application {
    pub fn new() -> Self {
        Self {
            config: None,
            services: Services::new(),
            router: Router::new(),
            validators: vec![],
            startup: vec![],
            shutdown: vec![],
            #[cfg(feature = "actuator")]
            health: None,
        }
    }
    pub fn config(mut self, config: Config) -> Self {
        self.config = Some(config);
        self
    }
    pub fn services(mut self, services: Services) -> Self {
        self.services = services;
        self
    }
    pub fn controller<C: Controller>(mut self) -> Self {
        self.validators.push(C::validate);
        self.router = self.router.merge(C::router());
        self
    }
    /// Macro-free routing. Validate custom extractor requirements with `require`.
    pub fn router(mut self, router: Router<Context>) -> Self {
        self.router = self.router.merge(router);
        self
    }
    pub fn require<T: Send + Sync + 'static>(mut self) -> Self {
        self.validators.push(Context::require::<T>);
        self
    }
    pub fn on_startup<F, Fut>(mut self, hook: F) -> Self
    where
        F: FnOnce(Context) -> Fut + Send + 'static,
        Fut: Future<Output = Result> + Send + 'static,
    {
        self.startup
            .push(Box::new(move |context| Box::pin(hook(context))));
        self
    }
    /// Cleanup hooks run in reverse registration order, including on startup failure.
    /// They must tolerate partial startup. All hooks are attempted even if one fails.
    pub fn on_shutdown<F, Fut>(mut self, hook: F) -> Self
    where
        F: FnOnce(Context) -> Fut + Send + 'static,
        Fut: Future<Output = Result> + Send + 'static,
    {
        self.shutdown
            .push(Box::new(move |context| Box::pin(hook(context))));
        self
    }
    #[cfg(feature = "actuator")]
    pub fn health(mut self, health: spring_rust_actuator::Health) -> Self {
        self.health = Some(health);
        self
    }
    pub fn build(mut self) -> Result<BuiltApplication> {
        let config = match self.config {
            Some(config) => config,
            None => ConfigLoader::from_process(".").load()?,
        };
        let address = SocketAddr::new(
            config.settings().server.address,
            config.settings().server.port,
        );
        self.services.singleton(config)?;
        let context = self.services.build();
        for validate in self.validators {
            validate(&context)?;
        }
        #[cfg(feature = "actuator")]
        if let Some(health) = &self.health {
            self.router = self.router.merge(health.router());
        }
        // Layer order (outside in): sanitize, assign ID, trace, propagate ID.
        // Paths, queries, arbitrary headers and bodies never enter framework spans.
        let router = self
            .router
            .layer(PropagateRequestIdLayer::x_request_id())
            .layer(
                TraceLayer::new_for_http()
                    .make_span_with(|request: &axum::http::Request<axum::body::Body>| {
                        let request_id = request
                            .headers()
                            .get("x-request-id")
                            .and_then(|value| value.to_str().ok())
                            .unwrap_or("");
                        tracing::info_span!("http_request", method = %request.method(), request_id)
                    })
                    .on_response(DefaultOnResponse::new().level(tracing::Level::INFO)),
            )
            .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
            .layer(axum::middleware::from_fn(sanitize_request_id))
            .with_state(context.clone());
        Ok(BuiltApplication {
            router,
            context,
            address,
            startup: self.startup,
            shutdown: self.shutdown,
            #[cfg(feature = "actuator")]
            health: self.health,
        })
    }
    pub async fn run(self) -> Result {
        self.build()?.run().await
    }
}

pub struct BuiltApplication {
    router: Router,
    context: Context,
    address: SocketAddr,
    startup: Vec<Hook>,
    shutdown: Vec<Hook>,
    #[cfg(feature = "actuator")]
    health: Option<spring_rust_actuator::Health>,
}
impl BuiltApplication {
    /// Router access is intended for in-process endpoint tests; it does not run hooks.
    pub fn router(&self) -> Router {
        self.router.clone()
    }
    pub fn context(&self) -> &Context {
        &self.context
    }
    pub async fn run(self) -> Result {
        // Install handlers before startup so signal registration errors are returned.
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let mut interrupt = signal(SignalKind::interrupt())?;
            let mut terminate = signal(SignalKind::terminate())?;
            self.run_until(async move {
                tokio::select! { _ = interrupt.recv() => {}, _ = terminate.recv() => {} }
            })
            .await
        }
        #[cfg(not(unix))]
        self.run_until(async {
            if let Err(error) = tokio::signal::ctrl_c().await {
                tracing::error!(%error, "signal handler failed");
            }
        })
        .await
    }
    pub async fn run_until(self, shutdown: impl Future<Output = ()> + Send + 'static) -> Result {
        let listener = TcpListener::bind(self.address).await?;
        self.serve(listener, shutdown).await
    }
    /// Serve an owned listener (port zero works in tests). Drains in-flight requests
    /// without a timeout. The host must enforce its own final termination deadline.
    pub async fn serve(
        mut self,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result {
        let address = listener.local_addr()?;
        #[cfg(feature = "actuator")]
        if let Some(health) = &self.health {
            health.set_ready(false);
        }
        for hook in std::mem::take(&mut self.startup) {
            if let Err(error) = hook(self.context.clone()).await {
                #[cfg(feature = "actuator")]
                if let Some(health) = &self.health {
                    health.set_ready(false);
                }
                let _ = cleanup(self.shutdown, self.context).await;
                return Err(error);
            }
        }
        #[cfg(feature = "actuator")]
        if let Some(health) = &self.health {
            health.set_ready(true);
        }
        #[cfg(feature = "actuator")]
        let health = self.health.clone();
        let signal = async move {
            shutdown.await;
            #[cfg(feature = "actuator")]
            if let Some(health) = &health {
                health.set_ready(false);
            }
            tracing::info!("draining HTTP requests");
        };
        tracing::info!(%address, "Spring Rust listening");
        let result = axum::serve(listener, self.router)
            .with_graceful_shutdown(signal)
            .await;
        #[cfg(feature = "actuator")]
        if let Some(health) = &self.health {
            health.set_ready(false);
        }
        let cleanup_result = cleanup(self.shutdown, self.context).await;
        result?;
        cleanup_result
    }
}
async fn cleanup(hooks: Vec<Hook>, context: Context) -> Result {
    let mut first_error = None;
    for hook in hooks.into_iter().rev() {
        if let Err(error) = hook(context.clone()).await {
            // Avoid logging arbitrary hook error strings: they may contain secrets.
            tracing::error!("application cleanup hook failed");
            if first_error.is_none() {
                first_error = Some(error);
            }
        }
    }
    first_error.map_or(Ok(()), Err)
}
/// Explicit, fallible process-global logging setup. Call once in the executable,
/// not from library constructors. Existing subscribers are never silently replaced.
pub fn init_logging(config: &Config) -> Result {
    let filter = EnvFilter::try_new(&config.settings().logging.level)?;
    match config.settings().logging.format {
        LogFormat::Console => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .try_init()?,
        LogFormat::Json => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .try_init()?,
    }
    Ok(())
}
#[cfg(feature = "actuator")]
pub use spring_rust_actuator::Health;

// A caller-controlled ID is only correlation metadata, never an authentication claim.
async fn sanitize_request_id(
    mut request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let values = request.headers().get_all("x-request-id");
    let valid = values.iter().count() == 1
        && values.iter().next().is_some_and(|value| {
            let bytes = value.as_bytes();
            !bytes.is_empty()
                && bytes.len() <= 128
                && bytes
                    .iter()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        });
    if !valid {
        request.headers_mut().remove("x-request-id");
    }
    next.run(request).await
}
