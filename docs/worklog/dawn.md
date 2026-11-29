# Dawn work log

## Boot artifacts · APS-23, APS-24, APS-25 and APS-30

Dawn uses the 32-bit Linux boot protocol to enter a relocatable x86-64 bzImage at 16 MiB. The loader validates signatures, protocol version, payload length, alignment and the kernel's full initialization window. It writes the zero page, E820 map and NUL-terminated command line, then places a gzip initramfs at the highest page-aligned address allowed by the RAM and kernel header limits. Invalid or overlapping ranges fail before RAM changes. The guest kernel validates and expands the gzip stream during boot. [Machine profile](../adr/0003-dawn-linux-boot-profile.md)

The normal workspace checks exercise truncation, incompatible headers, E820 encoding, invalid command lines and initramfs overlap. To check the real pinned Linux 6.12.60 image and initramfs, run these commands from the repository root on x86_64 Linux. An existing output directory from a regular fixture build works too. [Fixture prerequisites](../../fixtures/README.md)

```sh
fixture_dir=$(mktemp -d)
fixtures/build-linux.sh "$fixture_dir"
(cd "$fixture_dir" && sha256sum -c linux-artifacts.sha256)
APSIS_TEST_BOOT_FIXTURES="$fixture_dir" \
    cargo test --locked -p apsis-core actual_dawn_artifacts -- --ignored --nocapture
```

With 64 MiB of RAM, the checked fixture loaded at `0x1000000` and its initramfs occupied `0x3fff000..0x3fff1a9`. The test also compared the protected-mode payload and initramfs byte-for-byte against the files. Rust 1.100.0 format, Clippy, workspace tests and build passed.

This work establishes the boot data consumed by the runtime. Protected-mode vCPU setup, CPUID, interrupt and timer wiring, UART and the end-to-end QEMU lab boot are tracked separately in Dawn.
