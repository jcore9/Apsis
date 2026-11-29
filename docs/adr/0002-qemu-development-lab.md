# ADR 0002 · QEMU development lab

Status — Accepted for day-to-day development.

Run guest fixture tests in QEMU with TCG on disposable local guests. This replaces the initial Proxmox lab plan. The automated reference checks validate the tiny guest's serial byte and the Linux fixture's userspace marker and shutdown or halt path. Networking is disabled for these reference guests.

Apsis retains its Linux KVM runtime. A QEMU reference run covers the guest image and marker protocol. Apsis's KVM ioctls and VM lifecycle require a separate test under Linux with accessible `/dev/kvm`. Report the outer accelerator and whether any virtualization instructions were emulated whenever recording KVM evidence.
