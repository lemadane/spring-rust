# Phase 1 validation record

Validated locally on Linux with rustc 1.95.0 and cargo 1.95.0. Rust 1.88 is the
declared minimum and Cargo resolves compatible dependencies, but that compiler was
not independently exercised in this session. Cargo.lock records the resolved set.

Passed:

- `cargo fmt --all -- --check`
- `cargo check --workspace --all-targets`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`: 26 tests, including a compile-test harness with five
  reviewed compile-failure fixtures; no failing or ignored Rust tests.
- Isolated facade tests with no default features: core/config only, `web`, `macros`,
  `web,actuator`, and `macros,actuator` (the latter enables all features).
- Web crate tests and strict Clippy without the actuator feature.
- `RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --no-deps`.
- Both example executables built and `python3 scripts/smoke.py` passed: real HTTP,
  request-ID propagation, JSON log redaction, Hello World health, SIGTERM for Hello
  World, and SIGINT for dependency injection. All started processes were stopped.

Tests cover singleton identity, transient construction, duplicate/missing services,
configuration precedence/profiles/secret failures, strict unsupported settings,
HTTP methods/extractors/JSON rejections, generic dependency errors, opt-in probes,
startup and reverse cleanup ordering, cleanup errors and real in-flight draining.

CI is configured to reproduce the main checks, but no hosted CI execution is claimed.
No database, authentication, broker, real Java reference or JRust integration was
implemented or tested. No performance measurements were taken. No package was
published and package-name availability has not been verified.

## RSSR + HTMX todo example

Added `examples/todo-htmx` with five HTTP integration tests. The updated workspace
passes formatting, all-target checks, strict Clippy and all 31 Rust tests (including
the five compile-failure fixtures exercised by the existing macro test harness).

The optional `scripts/todo-browser.cjs` check passed with local Chrome/Playwright:
HTMX add/edit/complete/reopen/delete, inline 422 validation without document reloads,
CRUD with JavaScript disabled, and adding tasks at a 375px mobile viewport without
horizontal overflow. The desktop screenshot was inspected. Browser tests use a fresh
in-memory application and stop their server afterward. RSSR is pinned to Git commit
`2c3a7f2108b563aca933c6602818cca90f6796f0`; HTMX 2.0.11 and its license are vendored.
