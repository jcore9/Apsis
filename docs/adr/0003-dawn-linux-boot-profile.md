# ADR 0003 · Dawn Linux boot profile

Status — Selected for implementation.

## Boot entry

Load a relocatable x86-64 Linux `bzImage` through the x86 32-bit boot protocol, version 2.12 or newer. Load the protected-mode image at guest physical address `0x01000000` and start at its first byte. Set CR0.PE, leave paging and long mode disabled, and install a flat 4 GiB GDT with executable CS at selector `0x10` and writable DS, ES and SS at selector `0x18`. Set ESI to the zero page, ESP to the top of the boot stack, and EBX, EBP and EDI to zero. Start with interrupts disabled. Use one vCPU and a supported KVM CPUID profile that exposes long mode to the guest. The Linux entry code enables long mode.

## Guest layout

The initial profile uses 64–256 MiB of page-aligned RAM starting at zero. Ranges below list inclusive starts and exclusive ends.

| Address range | Use |
| --- | --- |
| `0x00000000–0x00001000` | Reserved low page |
| `0x00007000–0x00008000` | 4 KiB `boot_params` |
| `0x00008000–0x00009000` | GDT page |
| `0x0001e000–0x00020000` | Boot stack |
| `0x00020000–0x00021000` | NUL-terminated command line |
| `0x0009fc00–0x00100000` | Reserved legacy hole |
| `0x01000000 + init_size` | Kernel initialization window beginning at 16 MiB |
| Highest aligned RAM address below both RAM end and the header's inclusive `initrd_addr_max` | Gzip initramfs |

Reserve the zero page, GDT, stack, command line and legacy hole in E820. Report the remaining RAM, including the kernel and initramfs buffers. Linux reserves the loaded artifacts during boot. Validate image length, kernel alignment and initialization span, command-line capacity and the complete initramfs range before writing guest memory.

## Devices and fixture

Use the in-kernel KVM local APIC, I/O APIC, PIC and PIT. The I/O APIC is at `0xfec00000` and the local APIC is at `0xfee00000`, outside guest RAM. Leave the legacy PIC (`0x20–0x21`, `0xa0–0xa1`) and PIT (`0x40–0x43`, `0x61`) to KVM. Reserve the 16550-compatible COM1 range `0x3f8–0x3ff` and IRQ 4 for the Apsis UART. Handle idle and shutdown separately when wiring the Linux run loop.

Use the pinned Linux 6.12.60 x86-64 relocatable kernel and gzip initramfs from `fixtures/build-linux.sh`. The fixture enables ELF, external initrd, gzip and 8250 serial support. The initial command line is `console=ttyS0 rdinit=/init`. The expected userspace marker is `APSIS_INIT_OK`. The checked layout is an implementation prerequisite. Direct execution, interrupt delivery and shutdown are verified in the Dawn integration work.

[Linux x86 boot protocol](https://www.kernel.org/doc/html/v6.12/arch/x86/boot.html) · [Fixture build guide](../../fixtures/README.md)
