#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_ARMV7A_NONE_EABI_LINKER="${CARGO_TARGET_ARMV7A_NONE_EABI_LINKER:-$PWD/tools/armeabi-ld.sh}"
cargo-forge forge build --release
