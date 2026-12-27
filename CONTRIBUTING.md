# Contributing to kirca

Contributions are welcome. `kirca` stays intentionally zero-dependency in Rust (`0` crates in `Cargo.toml`) so native and WebAssembly builds remain fast, small, and self-contained.

## Local checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- selftest
```

To verify the WebAssembly target as well:

```bash
rustup target add wasm32-unknown-unknown
rustc --edition 2021 --crate-type cdylib -C opt-level=s -C lto=yes -C strip=symbols --target wasm32-unknown-unknown src/lib.rs -o docs/kirca.wasm
```

Please keep PRs focused, include deterministic tests in `src/selftest.rs` for any new SPICE device model, router heuristic, DRC rule, or export format, and avoid adding external crate dependencies.
