# Genesis work log

The [Linear roadmap](https://linear.app/jcore-apsis/document/roadmap-and-engineering-backlog-21114d7d1f7e) defines the nine acceptance criteria. The [implementation plan](https://linear.app/jcore-apsis/document/implementation-and-development-plan-cd612a20bd62) and [architecture](https://linear.app/jcore-apsis/document/architecture-5c4418df8449) supply the lab and design constraints.

| Ticket | Evidence and remaining work |
| --- | --- |
| APS-5 / GEN-01 | Two working crates, pinned Rust, lockfile, dependency policy and clean-checkout commands. |
| APS-6 / GEN-02 | Linux workflow with a conditional device preflight. Confirm a GitHub Actions run after publication. |
| APS-7 / GEN-03 | ADR 0001 captures ownership, reuse policy and unresolved decisions. |
| APS-8 / GEN-04 | AGENTS.md defines assignment scope, isolation, review and handoff. |
| APS-9 / GEN-05 | Lab runbook contains inventory commands and approval inputs. Awaiting authorized physical host inventory and approved VM configuration. |
| APS-10 / GEN-06 | Awaiting APS-9 and provisioning authorization. |
| APS-11 / GEN-07 | Device access preflight classifies open errors. API version, capabilities and VM/vCPU descriptor lifecycle remain open. |
| APS-12 / GEN-08 | Awaiting a qualified VM, full probe and reference guest. Local workspace has no KVM device. |
| APS-13 / GEN-09 | Fixture build, source pins, licenses and artifact verification remain open. |

## Validation on 2026-11-29

A fresh checkout on x86_64 Linux passed these commands with Rust 1.85.1.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --locked --offline
```

One unit test passed. The local probe command `cargo run --locked --offline -p apsis-kvm-probe` exited 1 and reported the missing device as expected. Actual KVM and nested execution were skipped because the workspace has no device.

The linked GitHub repository is empty. The candidate branch is local pending owner review of the Rust pin and approval to publish the first branch. GitHub Actions has yet to run. The lab owner has yet to provide read-only inventory or access on the actual Proxmox node.

## Rust 1.100.0

The repository owner selected Rust 1.100.0 for the workspace. On x86_64 Linux with a fresh Cargo target directory, all four commands above passed with Rust 1.100.0, including one unit test. GitHub publication awaits confirmation for the initial branch.

## APS-11 · KVM capability probe

The Linux x86_64 probe opens the system device, verifies KVM API 12 and user-memory support, then creates a VM and vCPU. Owned descriptors close on success and on early returns. The probe uses four scalar Linux UAPI requests and needs no external Rust dependency. The ABI constants were checked against Linux's `kvm.h`. Unsafe calls are limited to the KVM module and document descriptor ownership and argument constraints.

Rust 1.100.0 formatting, Clippy, tests and build passed. A test with `/dev/null` verifies the ioctl-error path. The executable returned exit 1 with the typed missing-device diagnostic on this machine. The success path and real nested execution await the lab.

## APS-12 · QEMU qualification

The Proxmox setup was superseded by the QEMU development lab. The baseline reference test passed both fixtures. A clean Linux 6.12.60 build with `APSIS_QEMU_KVM_PROBE` and the subsequent `fixtures/test-qemu-kvm.sh` passed with QEMU 10.0.13 using TCG and emulated AMD SVM. The Apsis probe from commit `8e5c97b` reported KVM API 12 and user-memory support, and created and closed VM and vCPU descriptors. The independent reference runner registered memory, received the expected COM1 byte and observed a HLT exit. The outer guest also halted.

The lab kernel SHA-256 was `10a22876feab8c05ea3fe81b279797ee22b90903d361e615c9367d00c0ab738d` and its initramfs SHA-256 was `e0f45ec467d393bd1878963b87df251cdc1af73735ca807925974c14d3df5332`. Native CPU and performance validation remain separate. See the [lab instructions](../../fixtures/README.md).

## APS-15 · KVM descriptor ownership

The capability probe uses the shared `apsis-kvm` crate. VM creation requires an opened, capability-checked KVM system descriptor. VM and vCPU descriptors have one owner, and Rust prevents the VM owner from being dropped ahead of a vCPU that borrows it. Callers can borrow a descriptor for the next integration work. No third-party Rust crate was added.

Rust 1.100.0 formatting, Clippy, tests and build passed. A compile-fail doctest checks the VM/vCPU drop order and the `/dev/null` test checks ioctl error propagation.

A static probe built with `RUSTFLAGS='-C target-feature=+crt-static' cargo build --locked --offline -p apsis-kvm-probe` passed the APS-12 QEMU lab check. Linux used its KVM driver over AMD SVM emulated by QEMU TCG. The independent reference runner also emitted the expected byte and halted.
