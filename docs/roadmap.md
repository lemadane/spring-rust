# Implementation roadmap

## Phase 1 — working native MVP (implemented)

Implement workspace and facade; typed singleton/transient registration; immutable
context; TOML/properties, profiles, environment and CLI configuration; Axum routing
and thin controller macros; startup/cleanup hooks; SIGINT/SIGTERM shutdown; console
and JSON tracing; opt-in health/readiness/liveness; Hello World and DI examples.
Validate formatting, workspace checks, strict Clippy, tests and feature combinations.

## Phase 2 — enterprise development (not implemented)

Add SQLx PostgreSQL/MySQL/SQLite pools, migrations, transactions and repositories;
parameter-bound query helpers; validation; established authentication/authorization
libraries and security integration tests; OpenAPI; persistent CRUD examples.
Add YAML after selecting a maintained parser and testing configuration equivalence.

## Phase 3 — interoperability (not implemented)

Add a broker adapter with real integration tests before adding more brokers;
Prometheus metrics, OpenTelemetry, expanded Actuator contracts, Rustls, HTTP clients,
optional Tonic, XML and Java 21 Spring Boot reference tests. Add service discovery
and remote config only against verified contracts. No direct JMS claim.

## Phase 4 — modernization (not implemented)

Analyze Java source/build metadata, report supported/manual/unsupported migrations,
generate reviewable Rust stubs and contract tests, add CLI commands and an explicitly
experimental JRust adapter only when its interface is documented.

## Phase 5 — production readiness (not implemented)

Security review, load/soak tests, controlled comparisons against Java 21, virtual
threads, GraalVM and plain Axum, containers, release policy and package-name checks.
No publishing or destructive operations without explicit authorization.

## Release gates

Each implemented feature needs meaningful tests. Every milestone must pass:
`cargo fmt --all -- --check`, `cargo check --workspace --all-targets`,
`cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
Feature combinations are checked separately. Benchmarks report measured data only;
no performance or AI-token savings are asserted without reproducible measurements.
