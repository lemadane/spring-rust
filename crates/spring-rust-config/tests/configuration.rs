use serde::Deserialize;
use spring_rust_config::ConfigLoader;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "spring-rust-config-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, content: &str) {
        std::fs::write(self.0.join(name), content).unwrap();
    }
    fn load(&self) -> ConfigLoader {
        ConfigLoader::new(&self.0)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn defaults_and_all_precedence_layers() {
    let dir = Directory::new();
    assert_eq!(dir.load().load().unwrap().settings().server.port, 8080);
    dir.write(
        "application.toml",
        "[server]\nport=8001\n[spring.profiles]\nactive='dev'\n[custom]\nlabel='base'\n",
    );
    dir.write(
        "application-dev.properties",
        "server.port=8002\ncustom.label=profile\n",
    );
    assert_eq!(dir.load().load().unwrap().settings().server.port, 8002);
    let env = vec![("SERVER_PORT".into(), "8003".into())];
    assert_eq!(
        dir.load()
            .environment(env.clone())
            .load()
            .unwrap()
            .settings()
            .server
            .port,
        8003
    );
    let config = dir
        .load()
        .environment(env)
        .arguments(["--server.port=8004".into()])
        .load()
        .unwrap();
    assert_eq!(config.settings().server.port, 8004);
    #[derive(Deserialize)]
    struct Custom {
        label: String,
    }
    assert_eq!(config.bind::<Custom>("custom").unwrap().label, "profile");
}
#[test]
fn override_selects_profile_and_custom_values_bind() {
    let dir = Directory::new();
    dir.write(
        "application.properties",
        "spring.profiles.active=dev\nserver.port=8001",
    );
    dir.write(
        "application-prod.toml",
        "[server]\nport=9000\n[custom]\nenabled=true\n",
    );
    let config = dir
        .load()
        .arguments(["--spring.profiles.active=prod".into()])
        .load()
        .unwrap();
    assert_eq!(config.settings().server.port, 9000);
    #[derive(Deserialize)]
    struct Custom {
        enabled: bool,
    }
    assert!(config.bind::<Custom>("custom").unwrap().enabled);
    assert!(config.bind::<Custom>("missing").is_err());
}
#[test]
fn secrets_resolve_without_leaking_in_errors() {
    let dir = Directory::new();
    dir.write("application.toml", "[custom]\npassword='${DB_PASSWORD}'");
    assert!(dir.load().load().is_err());
    #[derive(Deserialize)]
    struct Custom {
        password: String,
    }
    let config = dir
        .load()
        .environment([("DB_PASSWORD".into(), "sensitive-value".into())])
        .load()
        .unwrap();
    assert_eq!(
        config.bind::<Custom>("custom").unwrap().password,
        "sensitive-value"
    );
    dir.write("application.toml", "[server]\nport='${DB_PASSWORD}'");
    let error = dir
        .load()
        .environment([("DB_PASSWORD".into(), "sensitive-value".into())])
        .load()
        .err()
        .unwrap()
        .to_string();
    assert!(!error.contains("sensitive-value"));
    dir.write("application.toml", "[server]\nport='sensitive-value");
    assert!(
        !dir.load()
            .load()
            .err()
            .unwrap()
            .to_string()
            .contains("sensitive-value")
    );
}
#[test]
fn invalid_reserved_settings_fail_closed() {
    let dir = Directory::new();
    for property in [
        "server.port=65536",
        "server.address=localhost",
        "server.porrt=8080",
        "spring.datasource.url=postgres://localhost/db",
        "spring.profiles.active=../secret",
        "spring.application.name=",
        "logging.format=xml",
        "management.server.port=9000",
    ] {
        dir.write("application.properties", property);
        assert!(dir.load().load().is_err(), "accepted {property}");
    }
    std::fs::remove_file(dir.0.join("application.properties")).unwrap();
    assert!(
        dir.load()
            .environment([("SPRING_DATASOURCE_URL".into(), "hidden".into())])
            .load()
            .is_err()
    );
    assert!(
        dir.load()
            .arguments(["--server.port".into()])
            .load()
            .is_err()
    );
}
#[test]
fn unsupported_formats_ambiguity_and_properties_dialect_are_rejected() {
    let dir = Directory::new();
    dir.write("application.yaml", "server: {}");
    assert!(dir.load().load().is_err());
    std::fs::remove_file(dir.0.join("application.yaml")).unwrap();
    dir.write("application.toml", "");
    dir.write("application.properties", "");
    assert!(dir.load().load().is_err());
    std::fs::remove_file(dir.0.join("application.toml")).unwrap();
    for invalid in [
        "server.port=1\nserver.port=2",
        "custom.value=escaped\\n",
        "server.port:8080",
        "server.port=1\nserver.port.nested=2",
    ] {
        dir.write("application.properties", invalid);
        assert!(dir.load().load().is_err());
    }
}
#[test]
fn profiles_cannot_reselect_and_namespaced_environment_supports_custom_sections() {
    let dir = Directory::new();
    dir.write("application-dev.toml", "[spring.profiles]\nactive='prod'");
    assert!(
        dir.load()
            .arguments(["--spring.profiles.active=dev".into()])
            .load()
            .is_err()
    );
    #[derive(Deserialize)]
    struct Custom {
        count: usize,
    }
    let config = dir
        .load()
        .environment([("SPRING_RUST__CUSTOM__COUNT".into(), "42".into())])
        .load()
        .unwrap();
    assert_eq!(config.bind::<Custom>("custom").unwrap().count, 42);
}
