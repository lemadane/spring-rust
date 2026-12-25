# Contributing and troubleshooting

Read AGENTS.md and the architecture document. Keep public APIs small, code safe and
examples runnable. Add crates only for implemented functionality. Every feature
requires relevant tests; update the capability matrix when support changes. Use
`cargo doc --workspace --no-deps` to generate API documentation.

Run all four workspace gates in README and the feature matrix before proposing a
change. Cargo.lock records the tested dependency set. Compile-failure snapshots live
under `crates/spring-rust/tests/ui`; use `TRYBUILD=overwrite cargo test -p spring-rust
--test compile` only when intentionally updating diagnostics, then review each diff.
Normal test runs must not overwrite expectations.

- **Address in use:** change `--server.port=9090` or stop the other service.
- **Missing service:** register the concrete type expected by `Inject<T>` before build.
- **Invalid framework config:** check exact keys/types against the reference. Source
  values are intentionally absent from errors. YAML and unimplemented Spring keys fail.
- **JSON rejection:** send `Content-Type: application/json` and match your DTO fields.
- **Handler does not implement Handler:** check body extractor position, async signature,
  return type and Send bounds; do not hold a non-Send lock guard across await.
- **Readiness 503 in router tests:** router access does not execute lifecycle hooks.
- **Shutdown hangs:** a handler, stream or hook has not completed; use an external deadline.
- **Logger already installed:** let the executable own subscriber initialization once.

Do not publish any package without explicit authorization, package-name availability
checks, license/trademark review, security review and a release checklist. Performance
claims require saved raw measurements and an equivalent baseline.
