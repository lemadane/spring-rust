//! Rust-native enterprise application foundations. See the repository capability matrix.
pub use spring_rust_config as config;
pub use spring_rust_core::{Context, Error, Result, ServiceError, Services};
#[cfg(feature = "macros")]
pub use spring_rust_macros::{delete, get, head, main, options, patch, post, put, rest_controller};
#[cfg(feature = "actuator")]
pub use spring_rust_web::Health;
#[cfg(feature = "web")]
pub use spring_rust_web::{Application, BuiltApplication, Controller, Inject, axum, init_logging};
#[doc(hidden)]
#[cfg(feature = "macros")]
pub mod __private {
    pub use tokio;
}

pub mod prelude {
    #[cfg(feature = "actuator")]
    pub use crate::Health;
    #[cfg(feature = "web")]
    pub use crate::axum::{
        Json, Router,
        extract::{Path, Query, State},
        http::{HeaderMap, StatusCode},
        response::IntoResponse,
    };
    pub use crate::config::{Config, ConfigLoader};
    #[cfg(feature = "web")]
    pub use crate::{Application, Controller, Inject, init_logging};
    pub use crate::{Context, Error, Result, Services};
    #[cfg(feature = "macros")]
    pub use crate::{delete, get, head, options, patch, post, put, rest_controller};
    pub use std::sync::Arc;
}
