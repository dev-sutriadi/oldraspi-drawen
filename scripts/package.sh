#!/bin/sh
set -eu
target=arm-unknown-linux-musleabihf
export CARGO_TARGET_ARM_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld
export CARGO_TARGET_ARM_UNKNOWN_LINUX_MUSLEABIHF_RUSTFLAGS="-C target-cpu=arm1176jzf-s"
cargo build --release --locked --target "$target"
out=dist/rdrawen-armv6
mkdir -p "$out"
cp "target/$target/release/rdrawen" "$out/"
readelf -A "$out/rdrawen" | grep -F 'Tag_CPU_arch: v6'
readelf -A "$out/rdrawen" | grep -F 'Tag_ABI_VFP_args: VFP registers'
readelf -h "$out/rdrawen" | grep -F ARM
cp examples/siklus-air.rdrawen examples/stabilo.rdrawen README.md packaging/rdrawen.desktop "$out/"
cp assets/ruztpi-drawen.argb assets/ruztpi-drawen-16.png assets/ruztpi-drawen-32.png assets/ruztpi-drawen-48.png "$out/"
(cd dist && tar czf rdrawen-armv6.tar.gz rdrawen-armv6 && sha256sum rdrawen-armv6.tar.gz > SHA256SUMS)
