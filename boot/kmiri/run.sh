#!/usr/bin/env bash
# Run from any directory in the KMiri aggregate checkout.
set -euo pipefail
cd "$(dirname "$0")/../.."

case "${1:-test}" in
    test) features=kmiri ;;
    uaf) features=check-uaf ;;
    *) echo "Usage: $0 [test|uaf]" >&2; exit 2 ;;
esac

export RUSTUP_TOOLCHAIN=nightly-2026-11-16
target=x86_64-unknown-none
platform=kplat-x86_64
if [[ ! -e .config ]]; then
    cp "platforms/$platform/qemu_defconfig" .config
elif ! grep -qx 'MACHINE_X86_64_QEMU=y' .config; then
    echo "Expected the x86_64 QEMU .config. Existing configuration left intact." >&2
    exit 1
fi

export CARGO_TERM_QUIET=true
export TARGET_DIR="$PWD/target"
make defconfig
grep -qx 'KFEAT_ALLOC_SLAB=y' .config || { echo 'The KMiri entry requires slab.' >&2; exit 1; }
grep -qx 'BOOT_CONSOLE_ADDR=0x3f8' .config || { echo 'The KMiri entry requires COM1.' >&2; exit 1; }
host=$(rustc -vV | sed -n 's/^host: //p')
xconf="target/tools/xconfig/$host/debug/xconf"
"$xconf" gen-const --output-dir "target/kbuild/$platform"
"$xconf" gen-cargo

# Keep the fork and its cargo driver together, without installing over rustup.
if [[ -z ${KMIRI_BIN_DIR:-} ]]; then
    tools_dir="$PWD/target/kmiri-tools"
    (
        cd ../kmiri
        export CARGO_TARGET_DIR="$tools_dir" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
        cargo build --locked --bin miri
        cargo build --locked --manifest-path cargo-miri/Cargo.toml
    )
    KMIRI_BIN_DIR="$tools_dir/debug"
fi
export PATH="$KMIRI_BIN_DIR:$PATH"
export MIRI="$KMIRI_BIN_DIR/miri"
# Keep target metadata separate from the native build. The KMiri nightly
# deprecates fetch_update, which the kernel's pinned Rust still requires.
export CARGO_TARGET_DIR="$PWD/target/kmiri"
export CARGO_TARGET_X86_64_UNKNOWN_NONE_RUSTFLAGS="--cfg unittest --force-warn=deprecated"
export MIRIFLAGS="-Zkmiri-toml=$PWD/boot/kmiri/kmiri.toml -Zmiri-permissive-provenance -Zmiri-seed=0 ${MIRIFLAGS:-}"
exec cargo miri run --locked --target "$target" -p x-kernel-kmiri --features "$features"
