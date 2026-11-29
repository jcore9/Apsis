# Apsis

Apsis is a Rust userspace virtual machine monitor and host management platform for Linux/KVM. Genesis establishes the development workspace and qualification process for an isolated Proxmox development VM.

Install [rustup](https://rustup.rs/) and run the following from the repository root. The checked-in toolchain selects Rust 1.100.0, rustfmt and Clippy.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

On x86_64 Linux, run `cargo run --locked -p apsis-kvm-probe` under the intended account. Exit 0 confirms API version 12, user-memory support, and successful creation and closure of a VM and vCPU. Exit 1 includes the failing operation or capability. Guest execution requires separate evidence under APS-12.

- [Architecture decisions](docs/adr/0001-linux-kvm-scope.md)
- [Lab inventory and qualification](docs/lab.md)
- [Genesis work log](docs/worklog/genesis.md)
- [Apsis in Linear](https://linear.app/jcore-apsis/project/apsis-97c4b34d8cfa)

## First Light

On x86_64 Linux with access to `/dev/kvm`, build the tiny payload and run it through Apsis.

```sh
fixtures/build-small.sh /tmp/apsis-small
cargo run --locked -p apsis-vmm -- run-fixture /tmp/apsis-small/tiny.bin \
    --memory-mib 64 --timeout-ms 5000
```

The command prints `A` and exits successfully after the guest halts. See the [fixture guide](fixtures/README.md) to exercise the same executable inside the QEMU lab and the [First Light work log](docs/worklog/first-light.md) for evidence.
