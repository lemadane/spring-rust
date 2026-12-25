# Interoperability and modernization boundaries

Spring Rust exposes ordinary HTTP and JSON, which existing Spring Boot clients can
consume. This milestone tests Rust handlers and the minimal health response structure.
It does not yet contain a real Java reference application or automated cross-language
suite; interoperability beyond those local contracts has not been independently
verified. No binary compatibility with JARs, Java classes or annotations is implied.

The aggregate health representation follows the documented top-level `status` field
in the [Spring Boot health contract](https://docs.spring.io/spring-boot/api/rest/actuator/health.html).
Tests assert the minimal JSON object and success/failure statuses. There is no V2/V3
media-type negotiation, component detail tree or general Actuator compatibility.
HTTP lifecycle behavior follows [Axum's graceful shutdown interface](https://docs.rs/axum/0.8.9/axum/serve/struct.WithGracefulShutdown.html).
Request-ID layering follows [Tower HTTP's documented ordering](https://docs.rs/tower-http/0.6.11/tower_http/request_id/index.html).

## Incremental migration strategy

1. Inventory controllers, DTOs, persistence boundaries, auth policies and message
   contracts in the Java application. Capture observed behavior in contract tests.
2. Choose an independent endpoint or computational boundary; agree on error schemas,
   timestamps, decimal/large-integer encodings, nullability and request correlation.
3. Implement the Rust service alongside Java, preserving explicit schema ownership.
   Never allow independent migration tools to mutate the same database schema.
4. Compare behavior against a Java 21 reference service with representative fixtures,
   including failures, authentication and timeout behavior. Route a controlled share
   of traffic and retain a rollback path.
5. Expand only after developer review and operational evidence.

| Spring concept | Current Rust equivalent or limitation |
| --- | --- |
| `@SpringBootApplication` | Explicit Application builder and Tokio main |
| `@RestController`, method mappings | Controller impl and route attributes |
| `@Service`, `@Repository`, constructor injection | Ordinary structs/traits and explicit registration; no marker macros |
| `@ConfigurationProperties` | Serde custom section binding |
| Servlet thread-local MDC | Async tracing spans |
| JPA/Hibernate | No implementation; future direct SQLx and repository traits |
| Spring Security | No implementation |
| JMS and proprietary brokers | No direct support; future verified protocol/vendor adapter or external Java bridge |

The planned modernization analyzer must distinguish mechanical scaffolding, manual
review, unsupported libraries and architecture changes requiring approval. It must
never promise arbitrary semantic conversion. There is no analyzer or migration CLI
in this milestone. JRust integration remains a design extension until a documented,
working API is available; resource ownership and error serialization must be explicit.
