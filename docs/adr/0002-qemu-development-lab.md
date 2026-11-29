# ADR 0002 · QEMU development lab

Status — Accepted for day-to-day development.

Run guest fixture tests in QEMU with TCG on disposable local guests. This replaces the initial Proxmox lab plan. The automated reference checks validate the tiny guest's serial byte and the Linux fixture's userspace marker and shutdown or halt path. Networking is disabled for these reference guests.

Apsis retains its Linux KVM runtime. A QEMU reference run covers the guest image and marker protocol. Apsis's KVM ioctls and VM lifecycle require a separate test under Linux with accessible `/dev/kvm`. Report the outer accelerator and whether any virtualization instructions were emulated whenever recording KVM evidence.

QEMU 10.0.13 can emulate AMD SVM for this lab. The dedicated build boots Linux 6.12.60 with built-in `kvm_amd`, then runs the Apsis KVM capability probe and an independent C reference runner through the guest's actual `/dev/kvm`. The reference runner registers RAM, executes the tiny fixture, and checks its COM1 and HLT exits. This is the Genesis qualification path for the development lab. Later qualification on native Linux/KVM can validate actual CPU support, performance and host integration.

[Lab commands and prerequisites](../../fixtures/README.md)
