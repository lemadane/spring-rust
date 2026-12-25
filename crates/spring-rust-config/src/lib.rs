//! Deterministic configuration with strict reserved keys and typed custom sections.
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use spring_rust_core::Result;
use std::{
    collections::BTreeMap,
    net::IpAddr,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Server {
    pub address: IpAddr,
    pub port: u16,
}
impl Default for Server {
    fn default() -> Self {
        Self {
            address: IpAddr::from([127, 0, 0, 1]),
            port: 8080,
        }
    }
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub server: Server,
    pub spring: Spring,
    pub logging: Logging,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spring {
    pub application: ApplicationName,
    pub profiles: Profiles,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApplicationName {
    pub name: String,
}
impl Default for ApplicationName {
    fn default() -> Self {
        Self {
            name: "spring-rust-app".into(),
        }
    }
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profiles {
    pub active: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Logging {
    pub level: String,
    pub format: LogFormat,
}
impl Default for Logging {
    fn default() -> Self {
        Self {
            level: "info".into(),
            format: LogFormat::Console,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    #[default]
    Console,
    Json,
}

/// Configuration values intentionally do not implement Debug: they may contain secrets.
#[derive(Clone)]
pub struct Config {
    value: Value,
    settings: Settings,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            value: json!({}),
            settings: Settings::default(),
        }
    }
}
impl Config {
    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    /// Deserialize a custom section. Serde reports missing required fields.
    pub fn bind<T: DeserializeOwned>(&self, section: &str) -> Result<T> {
        let value = lookup(&self.value, section)
            .ok_or_else(|| format!("missing configuration section `{section}`"))?;
        serde_json::from_value(value.clone()).map_err(|_| {
            format!("invalid configuration section `{section}` (check required fields and types)")
                .into()
        })
    }
}

/// Sources are supplied explicitly for deterministic tests; `from_process` snapshots
/// environment/arguments without changing process-global environment state.
pub struct ConfigLoader {
    directory: PathBuf,
    environment: BTreeMap<String, String>,
    arguments: Vec<String>,
}
impl ConfigLoader {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            environment: BTreeMap::new(),
            arguments: vec![],
        }
    }
    pub fn from_process(directory: impl Into<PathBuf>) -> Self {
        Self::new(directory)
            .environment(std::env::vars())
            .arguments(std::env::args().skip(1))
    }
    pub fn environment(mut self, pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        self.environment = pairs.into_iter().collect();
        self
    }
    pub fn arguments(mut self, arguments: impl IntoIterator<Item = String>) -> Self {
        self.arguments = arguments.into_iter().collect();
        self
    }
    pub fn load(self) -> Result<Config> {
        let mut value = read_file(&self.directory, "application")?;
        let mut overrides = json!({});
        for (key, raw) in &self.environment {
            let path = if let Some(key) = key.strip_prefix("SPRING_RUST__") {
                Some(key.to_lowercase().replace("__", "."))
            } else {
                match key.as_str() {
                    "SERVER_PORT" => Some("server.port".into()),
                    "SERVER_ADDRESS" => Some("server.address".into()),
                    "SPRING_APPLICATION_NAME" => Some("spring.application.name".into()),
                    "SPRING_PROFILES_ACTIVE" => Some("spring.profiles.active".into()),
                    "LOGGING_LEVEL" => Some("logging.level".into()),
                    "LOGGING_FORMAT" => Some("logging.format".into()),
                    _ if key.starts_with("SPRING_")
                        || key.starts_with("SERVER_")
                        || key.starts_with("LOGGING_")
                        || key.starts_with("MANAGEMENT_") =>
                    {
                        return Err(format!("unsupported reserved environment key `{key}`").into());
                    }
                    _ => None,
                }
            };
            if let Some(path) = path {
                set(&mut overrides, &path, scalar(raw))?;
            }
        }
        for argument in &self.arguments {
            let (key, raw) = argument
                .strip_prefix("--")
                .and_then(|s| s.split_once('='))
                .ok_or("configuration arguments must use --key=value")?;
            set(&mut overrides, key, scalar(raw))?;
        }
        let mut selection = value.clone();
        merge(&mut selection, overrides.clone());
        let profile = lookup(&selection, "spring.profiles.active")
            .map(|v| v.as_str().ok_or("spring.profiles.active must be a string"))
            .transpose()?
            .map(str::to_owned);
        if let Some(profile) = &profile {
            if profile.is_empty()
                || !profile
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(
                    "profile must contain only ASCII letters, numbers, hyphens or underscores"
                        .into(),
                );
            }
            let profile_value = read_file(&self.directory, &format!("application-{profile}"))?;
            if lookup(&profile_value, "spring.profiles.active").is_some() {
                return Err("profile files cannot change spring.profiles.active".into());
            }
            merge(&mut value, profile_value);
        }
        merge(&mut value, overrides);
        resolve_secrets(&mut value, &self.environment)?;
        if value.get("management").is_some() {
            return Err("management configuration is not implemented; enable health explicitly in application code".into());
        }
        let mut reserved = Map::new();
        for key in ["server", "spring", "logging"] {
            if let Some(v) = value.get(key) {
                reserved.insert(key.into(), v.clone());
            }
        }
        let settings: Settings = serde_json::from_value(Value::Object(reserved))
            .map_err(|_| "invalid or unsupported framework configuration; check server, spring and logging keys and value types")?;
        if settings.spring.application.name.trim().is_empty() {
            return Err("spring.application.name cannot be empty".into());
        }
        Ok(Config { value, settings })
    }
}
fn lookup<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, key| v.get(key))
}
fn scalar(raw: &str) -> Value {
    match serde_json::from_str(raw) {
        Ok(v @ (Value::Bool(_) | Value::Number(_))) => v,
        _ => Value::String(raw.into()),
    }
}
fn set(value: &mut Value, path: &str, new: Value) -> Result {
    let keys: Vec<_> = path.split('.').collect();
    if keys.iter().any(|key| {
        key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }) {
        return Err("configuration keys must be nonempty dotted identifiers".into());
    }
    let mut current = value;
    for key in &keys[..keys.len() - 1] {
        let object = current
            .as_object_mut()
            .ok_or("conflicting configuration key shapes")?;
        current = object.entry(*key).or_insert_with(|| json!({}));
    }
    let object = current
        .as_object_mut()
        .ok_or("conflicting configuration key shapes")?;
    object.insert(keys[keys.len() - 1].into(), new);
    Ok(())
}
fn merge(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Object(base), Value::Object(overlay)) => {
            for (key, value) in overlay {
                merge(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, overlay) => *base = overlay,
    }
}
fn read_file(directory: &Path, stem: &str) -> Result<Value> {
    for extension in ["yaml", "yml"] {
        if directory.join(format!("{stem}.{extension}")).exists() {
            return Err("YAML configuration is not supported in Phase 1; use TOML or the documented properties subset".into());
        }
    }
    let files: Vec<_> = ["toml", "properties"]
        .into_iter()
        .map(|extension| directory.join(format!("{stem}.{extension}")))
        .filter(|path| path.exists())
        .collect();
    if files.len() > 1 {
        return Err("ambiguous configuration: keep only one format per base/profile file".into());
    }
    let Some(path) = files.first() else {
        return Ok(json!({}));
    };
    let content = std::fs::read_to_string(path)?;
    if path
        .extension()
        .is_some_and(|extension| extension == "toml")
    {
        let value: toml::Value = toml::from_str(&content)
            .map_err(|_| "invalid TOML configuration (source values omitted)")?;
        return Ok(serde_json::to_value(value)?);
    }
    let mut value = json!({});
    for (index, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        if line.contains('\\') {
            return Err(format!(
                "properties line {}: escapes and continuations are not supported",
                index + 1
            )
            .into());
        }
        let (key, raw) = line
            .split_once('=')
            .ok_or_else(|| format!("properties line {}: expected key=value", index + 1))?;
        if lookup(&value, key.trim()).is_some() {
            return Err(format!("properties line {}: duplicate key", index + 1).into());
        }
        set(&mut value, key.trim(), scalar(raw.trim()))?;
    }
    Ok(value)
}
fn resolve_secrets(value: &mut Value, environment: &BTreeMap<String, String>) -> Result {
    match value {
        Value::String(raw) if raw.contains("${") => {
            let name = raw
                .strip_prefix("${")
                .and_then(|s| s.strip_suffix('}'))
                .ok_or("secret references must occupy the entire value: ${ENV_NAME}")?;
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err("invalid secret reference".into());
            }
            *raw = environment
                .get(name)
                .ok_or("required secret environment variable is missing")?
                .clone();
        }
        Value::Object(map) => {
            for value in map.values_mut() {
                resolve_secrets(value, environment)?;
            }
        }
        Value::Array(array) => {
            for value in array {
                resolve_secrets(value, environment)?;
            }
        }
        _ => {}
    }
    Ok(())
}
