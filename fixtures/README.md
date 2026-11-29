# Genesis guest fixtures

Run from the repository root on x86_64 Linux. The assembly sources are MIT-licensed. Linux 6.12.60 is fetched from kernel.org under the terms of its upstream COPYING and LICENSES files. This pin is for isolated guest tests.

```sh
fixtures/build-small.sh /tmp/apsis-small
fixtures/build-linux.sh /tmp/apsis-linux
(cd /tmp/apsis-linux && sha256sum -c linux-artifacts.sha256)
```

The small build requires GNU binutils 2.44, as provided by Debian 13, plus GNU coreutils. It verifies the raw real-mode fixture and the static x86_64 init ELF against checked-in hashes before copying either artifact. The real-mode fixture writes ASCII `A` to COM1 at port `0x3f8`, then halts.

The Linux build also requires GCC, make, flex, bison, m4, bc, libelf and zlib development headers, gzip, xz, tar and curl. Pass a verified local archive as the second argument for an offline build. The script checks the published source hash before extracting, fixes build identity and timestamps, and writes artifact hashes. Use the same compiler and build-tool versions when comparing outputs across machines. [Kernel.org checksum manifest](https://cdn.kernel.org/pub/linux/kernel/v6.x/sha256sums.asc)

For a serial boot test, pass `console=ttyS0 rdinit=/init` on the kernel command line. Expect `APSIS_INIT_OK` followed by a power-off request from PID 1. On the current QEMU PC profile the kernel reports that power-off is unavailable and halts, so the emulator exits by timeout. This reference test boots the fixtures directly in QEMU.

The QEMU reference test uses TCG and runs both guest fixtures from the output directories above.

```sh
fixtures/test-qemu.sh /tmp/apsis-small /tmp/apsis-linux
```

The test verifies the artifact checksums, boots the seven-byte payload from a temporary floppy, checks its exact serial byte, and then boots Linux and checks the userspace marker and shutdown path. It requires `qemu-system-x86_64` and GNU coreutils. Set `QEMU_SYSTEM_X86_64` to an alternate executable when needed.

[QEMU development lab decision](../docs/adr/0002-qemu-development-lab.md)

## KVM inside the QEMU lab

With QEMU 10.0.13, TCG can emulate the AMD SVM instructions needed by this small test. The lab kernel builds KVM and KVM AMD into Linux 6.12.60. It boots a separate initramfs with a static Apsis probe and a C reference runner. Run the following from the repository root.

```sh
lab_target=x86_64-unknown-linux-gnu
lab_dir=$(mktemp -d)
RUSTFLAGS='-C target-feature=+crt-static' cargo build --locked --target "$lab_target" -p apsis-kvm-probe
APSIS_QEMU_KVM_PROBE="$PWD/target/$lab_target/debug/apsis-kvm-probe" \
    fixtures/build-linux.sh "$lab_dir"
fixtures/test-qemu-kvm.sh "$lab_dir"
```

The lab build also needs static libc and Linux UAPI headers. The test uses QEMU's `max,svm=on` CPU with nested page tables disabled in the guest KVM driver. It requires API 12, a successful Apsis probe, the reference guest's COM1 byte and HLT exit, and the outer guest's explicit halt. The outer timeout covers a stuck KVM run. This validates the Linux KVM interface over an emulated CPU. The First Light profile below also tests the Apsis VMM runner.

## First Light in QEMU

Run from the repository root on x86_64 Linux with rustup and `qemu-system-x86_64`. The lab has been verified with QEMU 10.0.13. The host can run it without `/dev/kvm`.

Install the fixture build tools and static libc. On Debian 13 the corresponding packages are:

```sh
sudo apt install build-essential binutils coreutils flex bison m4 bc libelf-dev \
    zlib1g-dev gzip xz-utils tar curl qemu-system-x86
```

Build the executables and lab image, then run the acceptance test. The Linux kernel build can take several minutes.

```sh
lab_target=x86_64-unknown-linux-gnu
lab_dir=$(mktemp -d)
RUSTFLAGS='-C target-feature=+crt-static' cargo build --locked --target "$lab_target" \
    -p apsis-kvm-probe -p apsis-vmm
APSIS_QEMU_KVM_PROBE="$PWD/target/$lab_target/debug/apsis-kvm-probe" \
    APSIS_QEMU_KVM_RUNNER="$PWD/target/$lab_target/debug/apsis-vmm" \
    fixtures/build-linux.sh "$lab_dir"
fixtures/test-qemu-kvm.sh "$lab_dir" --first-light
```

The last command verifies the artifact checksums and exits with status 0 when these lines appear.

```text
Guest Linux KVM probe passed (API 12); nested reference guest emitted A and halted
First Light passed eight runs, guest RAM read/write, three error paths and worker cleanup
```

The lab checks eight consecutive tiny runs, a guest RAM write and read, unknown-port handling, a halt without a marker, cancellation after 250 ms, and a successful run after cancellation. Use the same `lab_dir` to rerun the test without rebuilding the image. The test script accepts `QEMU_SYSTEM_X86_64` if QEMU is installed under a different executable name or path.
