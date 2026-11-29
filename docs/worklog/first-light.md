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

## APS-17 through APS-22 · Apsis KVM runner

The Rust runner takes ownership of a page-aligned RAM allocation, registers it in slot zero and configures a single fresh x86 real-mode vCPU. No file descriptor can be duplicated through the public VM and vCPU interfaces. The vCPU mapping is unmapped before its descriptor closes, the VM closes before RAM is released, and failure paths follow the same ownership order. The KVM request codes, register sizes, and exit field offsets were cross-checked against the Linux x86_64 UAPI headers.

First Light expects exactly one `A` on COM1 followed by HLT. Other ports, unexpected exit reasons, malformed exit data, and missing or repeated markers report errors. The supervisor starts an isolated worker, kills it if the configured deadline expires, and reaps it before returning. The worker uses a parent-death signal and a backup alarm. For a minimal initramfs without procfs, it locates its executable through Linux's `AT_EXECFN` auxiliary vector.

The lab uses Linux 6.12.60 under QEMU 10.0.13 TCG with emulated AMD SVM. The exact build and acceptance commands are in the [fixture guide](../../fixtures/README.md). Tests cover eight consecutive tiny runs, a guest write and read through registered RAM, wrong-port and missing-marker errors, a 250 ms timeout on a spinning guest, successful recovery, and an empty child-process table at the end. The result qualifies First Light in the development lab. Native hardware qualification remains separate.

The local workspace has no `/dev/kvm`. Rust 1.100.0 formatting, lint, workspace tests and build run without KVM. The nested QEMU lab supplies the KVM execution evidence.

## APS-130 · CLI argument parsing

`apsis-vmm` uses `clap` 4.6.10 for typed parsing, range validation, help and the hidden worker subcommand. The public `run-fixture` arguments and defaults are unchanged. Cargo.lock records the full dependency tree. The direct dependency is MIT OR Apache-2.0. The transitive license expressions are MIT OR Apache-2.0, MIT, and (MIT OR Apache-2.0) AND Unicode-3.0.

Rust 1.100.0 formatting, Clippy, tests and build passed. Parser tests cover non-UTF-8 payload paths, defaults and out-of-range values. The static Linux build uses an explicit target so the derive macro builds for the host. Reusing the qualified First Light kernel with newly packaged executables, the nested QEMU test passed all eight tiny runs, guest RAM I/O, error paths and worker cleanup.
