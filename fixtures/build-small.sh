#!/bin/sh
set -eu

fixture_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
output_dir=${1:?Usage: build-small.sh OUTPUT_DIRECTORY}
mkdir -p "$output_dir"
work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
export LC_ALL=C

as --32 "$fixture_dir/tiny.S" -o "$work_dir/tiny.o"
objcopy -O binary -j .text "$work_dir/tiny.o" "$work_dir/tiny.bin"
as --64 "$fixture_dir/init.S" -o "$work_dir/init.o"
ld -m elf_x86_64 --build-id=none -s -static "$work_dir/init.o" -o "$work_dir/init"
(cd "$work_dir" && sha256sum -c "$fixture_dir/small.sha256")

cp "$work_dir/tiny.bin" "$work_dir/init" "$output_dir/"
