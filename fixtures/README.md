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

A software-only Linux smoke test can run on a host without KVM.

```sh
timeout 30 qemu-system-x86_64 -accel tcg -m 128M -nodefaults \
    -display none -serial stdio -nic none \
    -kernel /tmp/apsis-linux/bzImage -initrd /tmp/apsis-linux/initramfs.cpio.gz \
    -append 'console=ttyS0 rdinit=/init' > /tmp/apsis-linux/serial.log 2>&1
# A halted guest can produce timeout exit status 124. Check the serial log.
tr -d '\r' < /tmp/apsis-linux/serial.log | grep -x APSIS_INIT_OK
grep -E 'reboot: (Power down|Power off not available: System halted instead)' \
    /tmp/apsis-linux/serial.log
```

The raw tiny payload was also checked under QEMU 10.0.13 with TCG. A temporary 1440 KiB floppy image placed the payload at byte zero and the BIOS signature `55 aa` at offsets 510–511. QEMU emitted exactly one serial byte (`41` hex). The run was bounded by a timeout after the payload halted.
