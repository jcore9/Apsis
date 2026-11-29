# ADR 0001 · Linux/KVM development and runtime boundaries

Status — Accepted architecture direction from the Apsis charter. ADR 0002 updates the development lab. [QEMU development lab](0002-qemu-development-lab.md)

## Context

Apsis develops initially in a disposable x86_64 Linux VM on Proxmox. The same Linux/KVM runtime is intended to move to dedicated Linux hardware.

## Decision

The physical Proxmox server is L0, the Linux development VM is L1, and the guest managed by Apsis is L2. Apsis owns userspace guest memory layout, device behavior, exit handling and lifecycle. Linux/KVM supplies hardware virtualization. Proxmox provides the initial lab and its API is outside the runtime.

Prefer maintained KVM and guest-memory bindings for low-level interfaces once reviewed. Keep host-independent types independent of KVM. Record dependency versions and licenses, and document any unsafe boundary with ownership and lifetime invariants. Genesis starts with the workspace, validation, fixtures and lab qualification. First Light owns the first Apsis CPU execution path.

## Unresolved

Select exact wrapper versions and capability requirements for the probe and initial VMM. Confirm nesting policy, CPU exposure and the lab budget on the actual Proxmox node. Select the direct Linux boot profile in Dawn.

## ADR template

Record the title, status, context, decision, consequences, unresolved questions and evidence. Link the Linear issue and any superseded decision.
