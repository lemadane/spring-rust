# Services and application lifecycle

Construct dependencies as ordinary Rust values. There is no `@Autowired` equivalent
that scans packages, no reflection-based constructor graph, and no global container.

```rust,ignore
let repository = Arc::new(UserRepository::new(pool));
let service = UserService::new(repository.clone());
let mut services = Services::new();
services.shared(repository)?.singleton(service)?;
Application::new().services(services).controller::<UserController>().run().await?;
```

`shared(Arc<T>)` keeps existing shared ownership; `singleton(T)` wraps a value in
Arc. `transient(|| T)` creates a fresh value for each resolution. Transient factories
must be synchronous and infallible and should be cheap; async/fallible initialization
belongs in explicit constructors or startup hooks. A factory can capture dependencies
but receives no container, avoiding recursive hidden resolution. For trait-based
architecture, inject a concrete wrapper holding `Arc<dyn Repository>`.

`Services::build` freezes the registry into a cloneable `Context`. Duplicate service
types fail without replacing the original value. `Context::require::<T>` checks a
registration without constructing transients; `Context::get::<T>` returns an Arc.
Use this at composition boundaries, not throughout domain logic. Handler `Inject<T>`
extracts the registered service. Missing directly declared dependencies fail during
application build; unchecked custom extractors produce a generic HTTP 500 without
exposing type names. There is no request scope or automatic trait binding.

Constructor dependencies are ordered explicitly, so there is no container-managed
graph to cycle. This does not prove that arbitrary user-created Arc graphs are acyclic.
The application registers its resolved `Config` in the context automatically; do
not also register that type yourself. `services(...)` supplies the complete registry.

Startup hooks execute in registration order after binding and before serving.
Shutdown hooks execute in reverse order after in-flight requests drain. All cleanup
hooks are attempted even if one fails; the first cleanup error is returned. Failed
startup also runs all cleanup hooks, which must tolerate partially initialized
resources. Startup failure remains the primary returned error. Hook panics and forced
process termination are outside these guarantees. RAII remains the primary resource
cleanup mechanism.

```rust,ignore
Application::new()
    .on_startup(|context| async move { context.require::<UserService>()?; Ok(()) })
    .on_shutdown(|_context| async move { /* flush application-owned resources */ Ok(()) })
    .run().await?;
```

`run()` handles SIGINT and SIGTERM on Unix, Ctrl-C elsewhere. `build()?.run_until(future)`
uses an application-provided shutdown trigger. `serve(listener, future)` accepts an
owned listener for tests and custom deployment. Readiness becomes false when the
shutdown trigger completes, before drain begins. Draining and hooks have no internal
timeout. Streams can delay exit indefinitely; configure a final orchestrator deadline.
Cancelling/dropping the serving future does not guarantee async cleanup hooks run.
Signals received during startup are acted upon when startup completes; startup hooks
must be bounded by the application if timely shutdown during initialization matters.
