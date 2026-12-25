# Contributor and coding-agent instructions

Read README.md, docs/architecture.md and docs/roadmap.md before changing APIs.
This is a Rust 2024 workspace and an independent, early-stage framework.
Preserve user changes. Never publish packages or rewrite Git history without approval.

Keep adapters separate from core. Prefer ordinary constructors, typed registration,
Axum handlers and direct library access. Do not add unsafe code, mutable globals,
reflection, placeholder crates, speculative abstractions or custom cryptography.
Only create a crate when it has usable functionality. Record limitations honestly.
Keep macro diagnostics actionable and test both valid and invalid inputs.
Do not log configuration secrets, authorization headers or request bodies.

For changes run cargo fmt --all -- --check, cargo check --workspace --all-targets,
cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace,
and relevant optional feature checks. Avoid process environment mutation in tests;
pass deterministic environment snapshots. Network tests bind loopback port zero.
Update docs/examples alongside public APIs. Commit Cargo.lock for reproducibility.
