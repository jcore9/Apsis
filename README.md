# Apsis

Apsis is a Rust userspace virtual machine monitor and host management platform for Linux/KVM. Genesis establishes the development workspace and qualification process for an isolated Proxmox development VM.

Install [rustup](https://rustup.rs/) and run the following from the repository root. The checked-in toolchain selects Rust 1.100.0, rustfmt and Clippy.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

On x86_64 Linux, run `cargo run --locked -p apsis-kvm-probe` under the intended account to check whether it can open `/dev/kvm` for read/write. Exit 0 confirms device access only. Exit 1 indicates a missing device, denied access, another open error, or an unsupported OS or architecture. KVM API and VM/vCPU checks are tracked in [APS-11](https://linear.app/jcore-apsis/issue/APS-11/gen-07-implement-kvm-capability-probe). Guest execution requires separate evidence under APS-12.

- [Architecture decisions](docs/adr/0001-linux-kvm-scope.md)
- [Lab inventory and qualification](docs/lab.md)
- [Genesis work log](docs/worklog/genesis.md)
- [Apsis in Linear](https://linear.app/jcore-apsis/project/apsis-97c4b34d8cfa)
