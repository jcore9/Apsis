#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
    printf 'Usage: %s SMALL_FIXTURE_DIRECTORY LINUX_FIXTURE_DIRECTORY\n' "$0" >&2
    exit 2
fi

fixture_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
small_dir=$(CDPATH= cd -- "$1" && pwd)
linux_dir=$(CDPATH= cd -- "$2" && pwd)
qemu=${QEMU_SYSTEM_X86_64:-qemu-system-x86_64}
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT

(cd "$small_dir" && sha256sum -c "$fixture_dir/small.sha256")
(cd "$linux_dir" && sha256sum -c linux-artifacts.sha256)

# SeaBIOS loads sector zero at 0x7c00. The fixture has no address-dependent
# instructions and the remainder of the floppy image is zero-filled.
boot_image="$work_dir/boot.img"
truncate -s 1474560 "$boot_image"
dd if="$small_dir/tiny.bin" of="$boot_image" conv=notrunc status=none
printf '\125\252' | dd of="$boot_image" bs=1 seek=510 conv=notrunc status=none
printf A > "$work_dir/expected"

run_qemu() {
    duration=$1
    shift
    status=0
    timeout --kill-after=2 "$duration" "$qemu" -accel tcg -nodefaults \
        -display none -nic none "$@" || status=$?
    # The guest may halt without powering off the emulator.
    case "$status" in
        0|124) return 0 ;;
        *) return "$status" ;;
    esac
}

if ! run_qemu 5 -m 32M -serial "file:$work_dir/tiny.serial" \
    -drive "file=$boot_image,format=raw,if=floppy,readonly=on" -boot a \
    > "$work_dir/tiny.log" 2>&1 ||
    ! cmp -s "$work_dir/expected" "$work_dir/tiny.serial"; then
    printf 'Tiny QEMU guest did not emit exactly one ASCII A\n' >&2
    cat "$work_dir/tiny.log" >&2
    exit 1
fi
printf 'Tiny QEMU guest emitted A\n'

if ! run_qemu 30 -m 128M -serial stdio \
    -kernel "$linux_dir/bzImage" -initrd "$linux_dir/initramfs.cpio.gz" \
    -append 'console=ttyS0 rdinit=/init' > "$work_dir/linux.log" 2>&1; then
    cat "$work_dir/linux.log" >&2
    exit 1
fi
tr -d '\r' < "$work_dir/linux.log" > "$work_dir/linux.serial"
if ! grep -qx APSIS_INIT_OK "$work_dir/linux.serial" ||
    ! grep -Eq 'reboot: (Power down|Power off not available: System halted instead)$' "$work_dir/linux.serial"; then
    cat "$work_dir/linux.log" >&2
    printf 'Linux QEMU guest did not reach init and shut down or halt\n' >&2
    exit 1
fi
printf 'Linux QEMU guest reached APSIS_INIT_OK and completed its shutdown path\n'
