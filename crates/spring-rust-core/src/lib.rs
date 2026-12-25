//! Explicit service construction and immutable, application-owned context.
use std::{
    any::{Any, TypeId, type_name},
    collections::HashMap,
    fmt,
    sync::Arc,
};

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T = ()> = std::result::Result<T, Error>;
type Value = Arc<dyn Any + Send + Sync>;

enum Registration {
    Singleton(Value),
    Transient(Arc<dyn Fn() -> Value + Send + Sync>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ServiceError {
    Duplicate(&'static str),
    Missing(&'static str),
}
impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate(name) => write!(f, "service `{name}` is already registered"),
            Self::Missing(name) => write!(
                f,
                "service `{name}` is not registered; construct and register it before building the application"
            ),
        }
    }
}
impl std::error::Error for ServiceError {}

/// A mutable registry used only during construction. Factories receive no container:
/// capture explicitly constructed dependencies instead of hiding graph resolution.
#[derive(Default)]
pub struct Services {
    entries: HashMap<TypeId, Registration>,
}
impl Services {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn singleton<T: Send + Sync + 'static>(&mut self, value: T) -> Result<&mut Self> {
        self.shared(Arc::new(value))
    }
    pub fn shared<T: Send + Sync + 'static>(&mut self, value: Arc<T>) -> Result<&mut Self> {
        self.insert::<T>(Registration::Singleton(value))
    }
    pub fn transient<T, F>(&mut self, factory: F) -> Result<&mut Self>
    where
        T: Send + Sync + 'static,
        F: Fn() -> T + Send + Sync + 'static,
    {
        self.insert::<T>(Registration::Transient(Arc::new(move || {
            Arc::new(factory())
        })))
    }
    fn insert<T: 'static>(&mut self, registration: Registration) -> Result<&mut Self> {
        if self.entries.contains_key(&TypeId::of::<T>()) {
            return Err(Box::new(ServiceError::Duplicate(type_name::<T>())));
        }
        self.entries.insert(TypeId::of::<T>(), registration);
        Ok(self)
    }
    pub fn build(self) -> Context {
        Context {
            entries: Arc::new(self.entries),
        }
    }
}

/// Cheaply cloned immutable application context. Prefer `Inject<T>` in web handlers.
#[derive(Clone, Default)]
pub struct Context {
    entries: Arc<HashMap<TypeId, Registration>>,
}
impl Context {
    pub fn require<T: Send + Sync + 'static>(&self) -> Result {
        if self.entries.contains_key(&TypeId::of::<T>()) {
            Ok(())
        } else {
            Err(Box::new(ServiceError::Missing(type_name::<T>())))
        }
    }
    pub fn get<T: Send + Sync + 'static>(&self) -> Result<Arc<T>> {
        self.require::<T>()?;
        let value = match &self.entries[&TypeId::of::<T>()] {
            Registration::Singleton(value) => value.clone(),
            Registration::Transient(factory) => factory(),
        };
        value
            .downcast::<T>()
            .map_err(|_| "internal service type mismatch".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[test]
    fn singleton_identity_and_duplicate_preservation() {
        let mut services = Services::new();
        services.singleton(String::from("first")).unwrap();
        assert!(services.singleton(String::from("second")).is_err());
        let context = services.build();
        let a = context.get::<String>().unwrap();
        assert_eq!(&*a, "first");
        assert!(Arc::ptr_eq(&a, &context.get::<String>().unwrap()));
        assert!(context.require::<usize>().is_err());
    }
    #[test]
    fn transient_is_per_resolution_and_validation_does_not_construct() {
        let counter = Arc::new(AtomicUsize::new(0));
        let captured = counter.clone();
        let mut services = Services::new();
        services
            .transient(move || captured.fetch_add(1, Ordering::SeqCst))
            .unwrap();
        let context = services.build();
        context.require::<usize>().unwrap();
        assert_eq!(counter.load(Ordering::SeqCst), 0);
        assert_eq!(*context.get::<usize>().unwrap(), 0);
        assert_eq!(*context.get::<usize>().unwrap(), 1);
    }
}
