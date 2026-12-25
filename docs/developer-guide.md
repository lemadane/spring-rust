# From a Spring controller to Rust

A Java controller might look like this:

```java
@RestController
@RequestMapping("/api")
class HelloController {
    @GetMapping("/hello")
    String hello() { return "Hello, World!"; }
}
```

The equivalent executable Rust example is in `examples/hello-world`. A Rust
`struct` describes data; an `impl` holds its functions. `async fn` returns a future,
and Tokio drives it. `Result<T>` represents success or failure rather than throwing
exceptions. `?` returns an error to the caller. `Arc<T>` shares immutable ownership
across tasks; it does not make unsynchronized mutable data safe.

`#[rest_controller("/api")]` generates an implementation of `Controller`, not runtime
reflection. Each method has one routing attribute. Methods must be async associated
functions without `self` or type parameters. The application explicitly calls
`.controller::<HelloController>()`. Handler arguments are normal Axum extractors:

```rust,ignore
#[post("/users/{id}")]
async fn update(
    service: Inject<UserService>,
    Path(id): Path<u64>,
    Query(options): Query<UpdateOptions>,
    headers: HeaderMap,
    Json(input): Json<UpdateUser>,
) -> impl IntoResponse {
    // Body-consuming extractors such as Json must be last.
    (StatusCode::OK, [("x-operation", "update")], Json(service.update(id, input).await))
}
```

The fragment illustrates extractor ordering; domain types are application-defined.
Use `{id}` and `{*rest}` path syntax. Handler responses can be strings, `Json<T>`,
status/header tuples or ordinary Axum response types. JSON requests must have the
correct Content-Type. Malformed bodies and invalid path/query types are rejected by
Axum. Default Axum body limits apply; no unlimited upload policy is installed.
There is no automatic domain validation, XML parsing or content negotiation.

For macro-free routing:

```rust,ignore
let routes = Router::new().route(
    "/api/hello",
    spring_rust::axum::routing::get(|| async { "Hello, World!" }),
);
Application::new().router(routes).run().await?;
```

You may also implement `Controller::router` and `Controller::validate` yourself.
The public router state is `Context`; `Inject<T>` is the preferred handler dependency
boundary. For service types hidden behind aliases or custom extractors, declare
`.require::<YourService>()` explicitly. The macro checks directly written `Inject<T>`
arguments. Axum's handler trait checks extractor order and Send requirements.

Conflicting route registrations across controllers follow Axum's construction-time
panic behavior. Duplicated method/path pairs inside one macro impl are compile errors.
Avoid conditional methods; conditionally register the whole controller. Macro paths
currently require the dependency name `spring-rust` (Rust path `spring_rust`), so do
not rename that dependency. Macros require the facade's `web` feature for controllers;
the `main` macro can be used with only the `macros` feature.

The tests in `crates/spring-rust/tests/http.rs` exercise handlers without a network
port using `tower::ServiceExt::oneshot`. A built application's `router()` does not run
startup hooks and health stays unready until actual serving starts. Lifecycle tests
use a real loopback listener bound to port zero.
