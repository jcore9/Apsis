#!/bin/sh
set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ] || { [ "$#" -eq 2 ] && [ "$2" != "--first-light" ]; }; then
    printf 'Usage: %s KVM_LAB_FIXTURE_DIRECTORY [--first-light]\n' "$0" >&2
    exit 2
fi

fixture=$(CDPATH= cd -- "$1" && pwd)
qemu=${QEMU_SYSTEM_X86_64:-qemu-system-x86_64}
log=$(mktemp)
trap 'rm -f "$log"' EXIT
(cd "$fixture" && sha256sum -c linux-artifacts.sha256)

status=0
timeout --kill-after=2 30 "$qemu" -accel tcg -cpu max,svm=on,enforce=on \
    -m 256M -nodefaults -display none -serial stdio -nic none \
    -kernel "$fixture/bzImage" -initrd "$fixture/initramfs.cpio.gz" \
    -append 'console=ttyS0 rdinit=/init kvm_amd.npt=0' > "$log" 2>&1 || status=$?
if [ "$status" -ne 0 ] && [ "$status" -ne 124 ]; then
    cat "$log" >&2
    exit "$status"
fi
if ! tr -d '\r' < "$log" | awk '
    /^KVM API version: 12$/        { api = 1 }
    /^APSIS_EXIT probe=0$/         { probe = 1 }
    /^APSIS_REFERENCE_KVM=A,HLT$/  { guest = 1 }
    /^APSIS_EXIT reference=0$/     { reference = 1 }
    /^reboot: System halted$/      { halted = 1 }
    END { exit !(api && probe && guest && reference && halted) }
'; then
    cat "$log" >&2
    exit 1
fi
if [ "$#" -eq 2 ] && ! tr -d '\r' < "$log" | awk '
    /^APSIS_FIRST_LIGHT_RUNS=8$/  { runs = 1 }
    /^APSIS_FIRST_LIGHT_ERRORS=3$/ { errors = 1 }
    /^APSIS_EXIT first-light=0$/  { runner = 1 }
    /^APSIS_LAB_CHILDREN=0$/      { cleanup = 1 }
    END { exit !(runs && errors && runner && cleanup) }
'; then
    cat "$log" >&2
    exit 1
fi
printf 'Guest Linux KVM probe passed (API 12); nested reference guest emitted A and halted\n'
if [ "$#" -eq 2 ]; then
    printf 'First Light passed eight runs, guest RAM read/write, three error paths and worker cleanup\n'
fi
