# Configuration reference

`ConfigLoader::from_process(".").load()?` reads the current directory, an environment
snapshot and arguments after the executable name. Tests and embedded applications
should use `ConfigLoader::new(directory).environment(pairs).arguments(args)` or
`Config::default()`. Nothing mutates process environment. `Application::build` loads
process configuration unless `.config(config)` is supplied.

Precedence, lowest to highest: defaults, base file, selected profile file,
environment, command arguments. Only one of `application.toml` and
`application.properties` may exist. The same rule applies to each profile stem.
YAML files cause an error instead of being ignored. Missing files are allowed.
One profile can be selected by `spring.profiles.active`; valid names contain only
ASCII letters, digits, hyphens and underscores. A profile file cannot reselect the
profile. Overrides select the profile before it is loaded.

```toml
[server]
address = "127.0.0.1"
port = 8080
[spring.application]
name = "user-service"
[spring.profiles]
active = "dev"
[logging]
level = "info,spring_rust_web=debug"
format = "json"
[mail]
host = "mail.internal"
password = "${MAIL_PASSWORD}"
```

| Key | Default | Environment alias |
| --- | --- | --- |
| `server.address` | `127.0.0.1` | `SERVER_ADDRESS` |
| `server.port` | `8080` | `SERVER_PORT` |
| `spring.application.name` | `spring-rust-app` | `SPRING_APPLICATION_NAME` |
| `spring.profiles.active` | none | `SPRING_PROFILES_ACTIVE` |
| `logging.level` | `info` | `LOGGING_LEVEL` |
| `logging.format` | `console` (`json` supported) | `LOGGING_FORMAT` |

The server address must be a numeric IPv4/IPv6 address. Port zero requests an
OS-assigned port. Logging levels use tracing-subscriber EnvFilter syntax, not
Spring Boot's per-package property object. `RUST_LOG` is not implicitly consumed.
Reserved `server`, `spring`, and `logging` sections reject unknown properties.
This is the complete supported Spring-inspired property subset. For example,
`spring.datasource.url` is currently an error.

`SPRING_RUST__MAIL__HOST=mail.internal` maps to `mail.host`. Double underscores
separate sections and identifiers are lowercased. Namespaced environment variables
win over short aliases when both are supplied (lexicographic source ordering).
Unknown `SPRING_`, `SERVER_`, `LOGGING_` and all `MANAGEMENT_` aliases are rejected.
The unimplemented `management` section is rejected rather than treated as custom. Other unrelated
process variables are ignored unless referenced as secrets. CLI entries must use
`--key=value`; positional arguments and split `--key value` forms are rejected.
Duplicate CLI keys use the last value.

Properties support UTF-8 `dotted.key=value`, blank lines, and full-line `#`/`!`
comments. Surrounding whitespace is trimmed. Booleans and JSON-compatible numbers
are typed; other values are strings. Escapes, continuations, colon separators and
duplicate keys are rejected. This is deliberately not the full Java Properties
specification. TOML is preferred for arrays and strings that resemble numbers.

Secret references must occupy the whole string, e.g. `${MAIL_PASSWORD}`. They
resolve once to a string from the provided environment; missing references fail.
There is no shell execution, fallback interpolation, vault integration or recursive
expansion. Do not use secret references for numeric framework fields. Errors omit
source values, and the configuration object has no Debug implementation. Secrets
still live in process memory and do not have zeroization guarantees.

Bind custom sections with Serde:

```rust,ignore
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Mail { host: String, password: String }
let mail: Mail = config.bind("mail")?;
```

Missing required fields and invalid types fail binding. Custom sections remain
application-owned; call `bind` before serving to validate them. The checked-in JSON
schema describes normalized configuration; Rust validation remains authoritative.
