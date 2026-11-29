#!/bin/sh
set -eu

fixture_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
output_dir=${1:?Usage: build-linux.sh OUTPUT_DIRECTORY [SOURCE_ARCHIVE]}
mkdir -p "$output_dir"
output_dir=$(CDPATH= cd -- "$output_dir" && pwd)
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
archive=linux-6.12.60.tar.xz
probe=${APSIS_QEMU_KVM_PROBE:-}
runner=${APSIS_QEMU_KVM_RUNNER:-}
if [ -n "$runner" ] && [ -z "$probe" ]; then
    printf 'APSIS_QEMU_KVM_RUNNER also requires APSIS_QEMU_KVM_PROBE\n' >&2
    exit 2
fi

if [ "$#" -ge 2 ]; then
    cp "$2" "$work_dir/$archive"
else
    curl --fail --silent --show-error --location \
        "https://cdn.kernel.org/pub/linux/kernel/v6.x/$archive" \
        --output "$work_dir/$archive"
fi
(cd "$work_dir" && sha256sum -c "$fixture_dir/linux.sha256")

export LC_ALL=C TZ=UTC SOURCE_DATE_EPOCH=0
export KBUILD_BUILD_TIMESTAMP='Thu Jan  1 00:00:00 UTC 1970'
export KBUILD_BUILD_USER=apsis KBUILD_BUILD_HOST=fixture KBUILD_BUILD_VERSION=1

"$fixture_dir/build-small.sh" "$work_dir/artifacts"
if [ -n "$probe" ]; then
    cp "$probe" "$work_dir/artifacts/probe"
    if [ -n "$runner" ]; then
        cp "$runner" "$work_dir/artifacts/vmm"
    fi
    cc -static -O2 -Wall -Wextra -Werror "$fixture_dir/kvm-lab-init.c" \
        -o "$work_dir/artifacts/kvm-lab-init"
fi
tar -xJf "$work_dir/$archive" -C "$work_dir"
cd "$work_dir/linux-6.12.60"
make ARCH=x86_64 tinyconfig
scripts/config \
    --enable BINFMT_ELF --enable BLK_DEV_INITRD --enable RD_GZIP \
    --enable PRINTK --enable TTY --enable SERIAL_8250 --enable SERIAL_8250_CONSOLE \
    --enable RELOCATABLE --enable ACPI --enable EXPERT \
    --disable LOCALVERSION_AUTO --set-str LOCALVERSION '-apsis-fixture'
required_options='64BIT BINFMT_ELF BLK_DEV_INITRD RD_GZIP PRINTK TTY SERIAL_8250 SERIAL_8250_CONSOLE ACPI'
if [ -n "$probe" ]; then
    scripts/config --enable VIRTUALIZATION --enable KVM --enable KVM_AMD \
        --enable HIGH_RES_TIMERS --enable SMP
    required_options="$required_options KVM KVM_AMD"
fi
make ARCH=x86_64 olddefconfig
for option in $required_options; do
    if ! grep -qx "CONFIG_${option}=y" .config; then
        printf 'Required kernel option CONFIG_%s did not resolve to y\n' "$option" >&2
        exit 1
    fi
done
make ARCH=x86_64 -j "${APSIS_BUILD_JOBS:-2}" bzImage
cc -O2 usr/gen_init_cpio.c -o "$work_dir/gen_init_cpio"

cat > "$work_dir/artifacts/initramfs.list" <<'LIST'
dir /dev 0755 0 0
nod /dev/console 0600 0 0 c 5 1
LIST
if [ -n "$probe" ]; then
    cat >> "$work_dir/artifacts/initramfs.list" <<'LIST'
nod /dev/kvm 0600 0 0 c 10 232
file /init kvm-lab-init 0755 0 0
file /probe probe 0755 0 0
file /tiny.bin tiny.bin 0644 0 0
LIST
    if [ -n "$runner" ]; then
        printf 'file /vmm vmm 0755 0 0\n' >> "$work_dir/artifacts/initramfs.list"
    fi
else
    printf 'file /init init 0755 0 0\n' >> "$work_dir/artifacts/initramfs.list"
fi
(
    cd "$work_dir/artifacts"
    "$work_dir/gen_init_cpio" -t 0 initramfs.list > initramfs.cpio
    gzip -n -c initramfs.cpio > initramfs.cpio.gz
)
cp arch/x86/boot/bzImage "$output_dir/"
cp "$work_dir/artifacts/initramfs.cpio.gz" "$output_dir/"
(cd "$output_dir" && sha256sum bzImage initramfs.cpio.gz > linux-artifacts.sha256)
