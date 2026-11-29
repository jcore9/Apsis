# Genesis guest fixtures

Run from the repository root on x86_64 Linux. The assembly sources are MIT-licensed. Linux 6.12.60 is fetched from kernel.org under the terms of its upstream COPYING and LICENSES files. This pin is for isolated guest tests.

```sh
fixtures/build-small.sh /tmp/apsis-small
fixtures/build-linux.sh /tmp/apsis-linux
(cd /tmp/apsis-linux && sha256sum -c linux-artifacts.sha256)
```

The small build requires GNU binutils 2.44, as provided by Debian 13, plus GNU coreutils. It verifies the raw real-mode fixture and the static x86_64 init ELF against checked-in hashes before copying either artifact. The real-mode fixture writes ASCII `A` to COM1 at port `0x3f8`, then halts.

The Linux build also requires GCC, make, flex, bison, m4, bc, libelf and zlib development headers, gzip, xz, tar and curl. Pass a verified local archive as the second argument for an offline build. The script checks the published source hash before extracting, fixes build identity and timestamps, and writes artifact hashes. Use the same compiler and build-tool versions when comparing outputs across machines. [Kernel.org checksum manifest](https://cdn.kernel.org/pub/linux/kernel/v6.x/sha256sums.asc)

For a serial boot test, pass `console=ttyS0 rdinit=/init` on the kernel command line. Expect `APSIS_INIT_OK` followed by a power-off request from PID 1. On the current QEMU PC profile the kernel reports that power-off is unavailable and halts, so the emulator exits by timeout. Apsis VMM integration remains separate.

The QEMU reference test uses TCG and runs both guest fixtures from the output directories above.

```sh
fixtures/test-qemu.sh /tmp/apsis-small /tmp/apsis-linux
```

The test verifies the artifact checksums, boots the seven-byte payload from a temporary floppy, checks its exact serial byte, and then boots Linux and checks the userspace marker and shutdown path. It requires `qemu-system-x86_64` and GNU coreutils. Set `QEMU_SYSTEM_X86_64` to an alternate executable when needed.

[QEMU development lab decision](../docs/adr/0002-qemu-development-lab.md)

## KVM inside the QEMU lab

With QEMU 10.0.13, TCG can emulate the AMD SVM instructions needed by this small test. The lab kernel builds KVM and KVM AMD into Linux 6.12.60. It boots a separate initramfs with a static Apsis probe and a C reference runner. On Linux x86_64, build a static probe from the APS-11 branch, then run these commands from a checkout containing these fixtures.

```sh
# In a checkout of the Apsis KVM probe.
RUSTFLAGS='-C target-feature=+crt-static' cargo build --locked -p apsis-kvm-probe
probe="$(pwd)/target/debug/apsis-kvm-probe"

# In a checkout containing the lab scripts, with a fresh output directory.
APSIS_QEMU_KVM_PROBE="$probe" fixtures/build-linux.sh /tmp/apsis-kvm-lab
fixtures/test-qemu-kvm.sh /tmp/apsis-kvm-lab
```

The lab build also needs static libc and Linux UAPI headers. The test uses QEMU's `max,svm=on` CPU with nested page tables disabled in the guest KVM driver. It requires API 12, a successful Apsis probe, the reference guest's COM1 byte and HLT exit, and the outer guest's explicit halt. The outer timeout covers a stuck KVM run. This validates the Linux KVM interface over an emulated CPU. Native hardware results and the eventual Apsis VMM runner remain separate.

## First Light verification

Build both executable binaries statically from the repository root. Use a fresh output directory for the First Light profile.

```sh
lab_target=x86_64-unknown-linux-gnu
RUSTFLAGS='-C target-feature=+crt-static' cargo build --locked --target "$lab_target" \
    -p apsis-kvm-probe -p apsis-vmm
APSIS_QEMU_KVM_PROBE="$PWD/target/$lab_target/debug/apsis-kvm-probe" \
    APSIS_QEMU_KVM_RUNNER="$PWD/target/$lab_target/debug/apsis-vmm" \
    fixtures/build-linux.sh /tmp/apsis-first-light
fixtures/test-qemu-kvm.sh /tmp/apsis-first-light --first-light
```

The lab exercises the normal CLI entry point, including eight consecutive tiny runs, a guest RAM write and read, unknown-port handling, halt without a marker, cancellation after 250 ms, and one more successful run after cancellation. The init process confirms that no child is left to reap.
