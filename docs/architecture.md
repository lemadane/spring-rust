# Spring Rust architecture

Status: Phase 1 MVP implemented. The repository was empty at inspection.
Spring Rust is a working name, independent of and unaffiliated with Spring.
The core runs as a native Rust executable and requires neither Java nor a JVM.

## Boundaries

The workspace uses Rust 2024 and resolver 3. Only implemented modules get crates:

- `spring-rust-core`: immutable application context, explicit typed service registry,
  shared error/result types. No HTTP or global container.
- `spring-rust-config`: deterministic file/profile/environment/argument merging and
  typed binding. Reserved framework settings reject unknown fields.
- `spring-rust-web`: Axum application builder, controllers, service extraction,
  lifecycle hooks, structured request logging and graceful shutdown.
- `spring-rust-actuator`: opt-in health and lifecycle probes; no sensitive details.
- `spring-rust-macros`: thin syntactic routing and runtime entry-point helpers.
- `spring-rust`: feature-gated public facade and prelude.

Dependencies point from adapters to core. Applications own services and explicitly
register them. Constructors receive dependencies as ordinary Rust arguments.
Singletons are Arc-owned; transient factories capture their dependencies explicitly.
There is no reflection, global registry, scanning, automatic constructor graph,
service annotation that secretly registers types, or JVM dependency.

## Runtime flow

Load and validate configuration, construct services, freeze the context, validate
controller dependencies, construct routes, bind TCP, run startup hooks in order,
mark readiness, accept requests. On SIGINT/SIGTERM or an injected future, mark
unready, drain in-flight requests, run shutdown hooks in reverse order. A failed
startup triggers cleanup hooks. Logging installation is an explicit application
choice because subscribers are process-global and embedding must remain possible.

Handlers use Axum extractors and responses. `Inject<T>` extracts Arc<T> from the
immutable request state. Route macros validate directly written `Inject<T>`
requirements before binding. Manual controllers validate requirements explicitly.
Dependency aliases and custom extractors require explicit validation.

## Configuration boundary

Precedence: defaults < base file < selected profile file < recognized environment
variables < command arguments. A directory has at most one base file. Profiles
cannot escape the configuration directory. Reserved keys are validated, custom
sections bind through Serde, and secret references resolve from the supplied
environment snapshot without logging resolved values. Unsupported file formats
and reserved properties fail explicitly. No remote configuration in Phase 1.

## Architectural risks

1. Spring familiarity must not suggest semantic parity: publish a capability matrix,
   characterize the health subset, and defer compatibility claims until tested
   against a real Java 21 Spring Boot reference service.
2. Macro errors can obscure Rust errors: keep expansion small, use ordinary Axum
   handlers, reject unsupported signatures and test compile failures.
3. Runtime type lookup cannot prove an arbitrary dependency graph: constructors
   are explicit and ordered, registration is immutable after build, and factories
   cannot resolve through the container. User-created Arc cycles remain possible.
4. Graceful draining can wait indefinitely for streams: Phase 1 exposes the shutdown
   signal and documents orchestration deadlines; forced termination is external.
5. Public health endpoints can disclose internals: default to aggregate status and
   opt-in routing. Authentication, TLS termination and deployment boundaries must
   be reviewed before internet exposure.
6. Broad enterprise scope risks hollow APIs: SQLx, security, messaging, OpenTelemetry,
   JRust and modernization crates are created only with working implementations.
7. Name availability and trademarks require review before publication. All packages
   are non-publishable during this MVP; no name availability claim is made.

## Future extension seams

Use SQLx directly underneath repository traits; keep database drivers feature-gated.
Use established authentication/password/TLS libraries, never custom cryptography.
Messaging adapters own acknowledgments, retry and correlation semantics. JMS needs
an independently tested bridge or supported vendor interface. JRust requires a
verified documented interface and explicit resource/error ownership. Neither is
part of the core. Tracing spans provide async context; future OpenTelemetry adapters
must propagate W3C trace context across transports.
