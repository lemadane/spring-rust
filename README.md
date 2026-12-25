# Spring Rust

A Rust-native, Spring Boot-inspired application framework. **Phase 1 MVP**, not a
production-ready replacement for Spring Boot. Spring Rust is a working name and is
not affiliated with or endorsed by the Spring project. No JVM is required.

## Run it

Install stable Rust (Rust 2024; declared minimum 1.88), then from this repository:

```sh
cargo run -p hello-world
# In another terminal:
curl http://127.0.0.1:8080/api/hello
curl http://127.0.0.1:8080/actuator/health
```

Expected responses: `Hello, World!` and `{"status":"UP"}`. Press Ctrl-C to drain
requests and stop. To change the port: `cargo run -p hello-world -- --server.port=9090`.
The second example uses ordinary constructors and typed handler injection:

```sh
cargo run -p dependency-injection
curl http://127.0.0.1:8080/api/greet/Rust
```

Try the [RSSR + HTMX todo example](examples/todo-htmx/README.md) for a complete
server-rendered UI with add, edit, complete and delete actions:

```sh
cargo run -p todo-htmx -- --server.port=8765
# Open http://127.0.0.1:8765/
```

It stores tasks in memory and also works without JavaScript.

## Application code

```rust
use spring_rust::prelude::*;

struct HelloController;

#[rest_controller("/api")]
impl HelloController {
    #[get("/hello")]
    async fn hello() -> &'static str { "Hello, World!" }
}

#[spring_rust::main]
async fn main() -> Result<()> {
    Application::new().controller::<HelloController>().run().await
}
```

`run` loads configuration from the current directory and process environment/CLI.
Logging is explicitly installed with `init_logging(&config)`; the runnable examples
show this. Constructors do not install a process-global subscriber.

Packages are local and have `publish = false`. Use a path dependency on
`crates/spring-rust`; there is no published-package installation claim. Package
name availability must be checked before any future release.

## What works today

| Capability | Status |
| --- | --- |
| Native Tokio/Axum HTTP server | Implemented; configurable IP/port |
| Controllers | GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS macros; ordinary Router API |
| Request/response handling | Axum path/query/header/JSON extraction, status codes and headers |
| Services | Explicit constructors, typed singleton/transient registration, immutable context |
| Startup validation | Duplicate registration and missing directly declared `Inject<T>` dependencies |
| Configuration | TOML, documented properties subset, one profile, environment, CLI, typed custom sections, secret references |
| Lifecycle | Async startup hooks, reverse cleanup, SIGINT/SIGTERM, injectable shutdown, request draining |
| Observability | Console/JSON tracing, HTTP response logs, validated `x-request-id` propagation |
| Health | Opt-in aggregate health, liveness, readiness and cached custom checks |
| Tests | Unit, HTTP, real TCP lifecycle, configuration, macro compile-failure fixtures |
| YAML, XML, multipart conveniences, negotiation, validation | Not implemented as framework features |
| SQLx repositories, authentication/authorization, TLS | Planned for later milestones |
| Metrics, full Actuator, OpenTelemetry, gRPC | Planned; no full Spring Boot compatibility claim |
| Messaging, Java 21 reference tests, JRust, migration CLI | Planned; no placeholder crates |

The workspace contains only six implemented framework crates and three examples.
Default facade features are `web` and `macros`; `actuator` is opt-in. Disable defaults
for core/config-only use or enable `web` alone for macro-free HTTP applications.
Direct Axum access is available through `spring_rust::axum`.

## Verification

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p spring-rust --no-default-features
cargo test -p spring-rust --no-default-features --features web
cargo test -p spring-rust --no-default-features --features macros
cargo test -p spring-rust --all-features
cargo build -p hello-world -p dependency-injection
python3 scripts/smoke.py # Unix: real HTTP, JSON logs, SIGINT/SIGTERM
```

See the [validation record](docs/validation.md) for the tested environment and limits.

## Documentation

- [Architecture and risks](docs/architecture.md), [roadmap](docs/roadmap.md)
- [Java developer tutorial and REST guide](docs/developer-guide.md)
- [Configuration reference](docs/configuration.md), [JSON schema](docs/configuration.schema.json)
- [Dependency injection and lifecycle](docs/services-and-lifecycle.md)
- [Security and deployment](docs/deployment.md)
- [Interoperability and modernization boundaries](docs/interoperability.md)
- [Benchmark methodology](benchmarks/README.md)
- [Contribution and troubleshooting](CONTRIBUTING.md), [agent instructions](AGENTS.md)

Licensed under MIT. No benchmarks or AI-token savings are claimed.
