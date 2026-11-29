# First Light work log

## APS-14 · VM configuration

The core defines nonzero numeric VM IDs, byte and MiB memory sizes, and nonzero vCPU counts in a hardware-independent module. MiB conversion checks overflow. Backend resource limits and vCPU topology remain execution-layer concerns.

Validation on x86_64 Linux with Rust 1.100.0 used `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, and `cargo build --workspace --locked --offline`.

## APS-16 · Guest physical memory

First Light starts with one 4 KiB-aligned region for x86. The host buffer reserves alignment slack and never reallocates. Reads and writes check the complete guest physical range before slicing. Zero-length accesses fail, and a write across a region boundary leaves memory unchanged. The backing storage is initialized eagerly. Memory admission and hardware registration remain separate.

Rust formatting, Clippy, tests and build passed. Tests cover host alignment, zero-filled RAM, the last valid byte, boundary crossing, range overflow and empty accesses.

## APS-19 · Load the tiny guest

The flat payload loads at guest physical address `0x1000` with the real-mode code segment based at zero. The loader rejects empty input, region crossings and payloads that would extend beyond the 64 KiB segment. The marker is one ASCII `A` to COM1 at port `0x3f8`, followed by HLT in the fixture. The loader does not execute guest code.

Rust formatting, Clippy, tests and build passed. Tests check the seven-byte fixture stream, unchanged neighboring memory, empty input and out-of-range payloads.
