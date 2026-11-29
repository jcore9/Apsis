# First Light work log

## APS-14 · VM configuration

The core defines nonzero numeric VM IDs, byte and MiB memory sizes, and nonzero vCPU counts in a hardware-independent module. MiB conversion checks overflow. Backend resource limits and vCPU topology remain execution-layer concerns.

Validation on x86_64 Linux with Rust 1.100.0 used `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, and `cargo build --workspace --locked --offline`.
