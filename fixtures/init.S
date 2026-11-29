/* SPDX-License-Identifier: MIT */
.global _start
.section .text
_start:
    /* Only request power-off when running as guest PID 1. */
    mov $39, %eax
    syscall
    cmp $1, %eax
    jne exit_failure

    /* write(1, marker, marker_end - marker) */
    mov $1, %eax
    mov $1, %edi
    lea marker(%rip), %rsi
    mov $(marker_end - marker), %edx
    syscall

    /* reboot(LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2, POWER_OFF, NULL) */
    mov $169, %eax
    mov $0xfee1dead, %edi
    mov $0x28121969, %esi
    mov $0x4321fedc, %edx
    xor %r10d, %r10d
    syscall
exit_failure:
    mov $60, %eax
    mov $1, %edi
    syscall
    ud2

.section .rodata
marker:
    .ascii "APSIS_INIT_OK\n"
marker_end:

.section .note.GNU-stack,"",@progbits
