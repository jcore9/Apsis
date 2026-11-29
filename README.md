# Apsis

Apsis is a Rust userspace virtual machine monitor and host management platform for Linux/KVM. The development lab uses QEMU with software-emulated AMD SVM.

Install [rustup](https://rustup.rs/) and run the following from the repository root. The checked-in toolchain selects Rust 1.100.0, rustfmt and Clippy.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

On x86_64 Linux, run `cargo run --locked -p apsis-kvm-probe` under the intended account. Exit 0 confirms API version 12, user-memory support, and successful creation and closure of a VM and vCPU. Exit 1 includes the failing operation or capability. The First Light runner below exercises guest execution.

- [Architecture decisions](docs/adr/0001-linux-kvm-scope.md)
- [Logging and performance instrumentation proposal](docs/adr/0004-observability.md)
- [Lab inventory and qualification](docs/lab.md)
- [Genesis work log](docs/worklog/genesis.md)
- [Apsis in Linear](https://linear.app/jcore-apsis/project/apsis-97c4b34d8cfa)

## Run First Light

Run these commands from the repository root on x86_64 Linux. Install the pinned Rust toolchain through rustup. The fixture build uses GNU binutils 2.44 and GNU coreutils.

### Linux with KVM

Run as a user with read/write access to `/dev/kvm`.

```sh
cargo run --locked -p apsis-kvm-probe
fixture_dir=$(mktemp -d)
fixtures/build-small.sh "$fixture_dir"
cargo run --locked -p apsis-vmm -- run-fixture "$fixture_dir/tiny.bin"
```

The runner prints `A` and exits with status 0 after the guest halts. The default RAM is 64 MiB and the default deadline is 5000 ms. For available flags and arguments, run `cargo run --locked -p apsis-vmm -- run-fixture --help`.

### QEMU lab

Use the QEMU lab when the host has no `/dev/kvm`. It boots Linux with KVM enabled inside QEMU and tests the same Apsis runner. The guide includes prerequisites, copy-and-paste build commands and the expected test output. [Run First Light in QEMU](fixtures/README.md#first-light-in-qemu) · [First Light work log](docs/worklog/first-light.md)
