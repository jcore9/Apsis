# Genesis development lab

QEMU with TCG is the active reference environment. The fixture test exercises the serial protocol and Linux userspace without a physical lab. The historical Proxmox inventory below applies only if a physical lab is revisited. [QEMU fixture test](../fixtures/README.md) · [Lab decision](adr/0002-qemu-development-lab.md)

## Deferred Proxmox inventory and qualification

APS-9, APS-10 and APS-12 depend on access to the actual lab. The current workspace reports x86_64 Linux and no `/dev/kvm`. Physical host inventory, VM provisioning and L2 execution remain blocked.

## Read-only inventory on the authorized Proxmox node

```sh
pveversion
uname -r
lscpu
for setting in /sys/module/kvm_{intel,amd}/parameters/nested; do
    if [ -r "$setting" ]; then
        printf '%s ' "$setting"
        cat "$setting"
    fi
done
free -h
pvesm status
```

Record CPU vendor/model, kernel and Proxmox versions, nesting setting and resource headroom after accounting for current workloads. Get the lab owner to approve VM ID, CPU model, CPU/RAM/disk budget, storage, network attachment, access and recovery console before provisioning. The implementation plan's 4–8 vCPUs, 8–16 GiB RAM and 64–128 GiB disk are proposals subject to inventory and approval.

## Development VM and evidence

Capture the assigned VM configuration and recovery console access. In the development VM, record `uname -sm`, exposed `vmx` or `svm`, and device access under the intended account. Once APS-11 lands, capture KVM API version, required capabilities and VM/vCPU creation results. For APS-12, also record the reference guest or fixture checksum, command, exit status, expected marker and observed marker. If qualification fails, record the failing stage and next diagnostic.

Rollback applies to the approved disposable VM. Stop it, reconcile resources against its recorded VM ID, and have the lab owner approve removal of its dedicated resources. Keep existing workloads outside the lab procedure.
