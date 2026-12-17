# Contributing to Tachyon

Thank you for your interest in contributing to Tachyon!

## Development Setup

Tachyon is a single Rust crate with minimal dependencies (no external database or JVM required).

- Install a current stable Rust toolchain (`rustup toolchain install stable`) with `clippy` and `rustfmt`.
- Run the local verification checks before opening a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features --locked
```

## Coding & Safety Standards

- Format all Rust code with `cargo fmt --all` (configured by [`rustfmt.toml`](rustfmt.toml)).
- Keep production paths panic-free (`clippy::unwrap_used` is enabled in [`Cargo.toml`](Cargo.toml)). Return structured errors or clean CLI exit codes instead of panicking on user input or I/O failures.
- Every `unsafe` block must include a `// SAFETY:` comment justifying its invariants (`clippy::undocumented_unsafe_blocks` is enabled). Any safe wrapper around `unsafe` code must validate all bounds and preconditions up front and include unit tests covering invalid inputs.
- Add or update unit/integration tests for every bug fix or behavior change.

## Submitting Pull Requests

1. Fork the repository and create a topic branch from `main`.
2. Keep pull requests focused on a single bug fix or feature.
3. Explain the motivation, implementation approach, and verification performed in the PR description.
4. Ensure all CI checks (`Build & Test`, `Security Audit (RustSec)`, `CodeQL`, `Docker`) pass.

## Reporting Security Issues

Please do **not** report security vulnerabilities through public GitHub issues. Follow the instructions in [`SECURITY.md`](SECURITY.md).
