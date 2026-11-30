#!/bin/sh
# Packs both Horizon variants into dist/:
#   bottomless-pockets-horizon-native-<version>+mc<game>.hmod  (sources; the launcher compiles them)
#   bottomless-pockets-horizon-wasm-<version>+mc<game>.hmod    (mod.wasm, built here)
# Needs cargo-horizon-mod (and, for wasm, rustup: the tool installs its pinned toolchain).
set -eu
: "${HORIZON_SDK_BASE:=https://horizon-mirror.nikitagrimm.de}"
export HORIZON_SDK_BASE
here=$(cd "$(dirname "$0")" && pwd)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$here/native/horizon-mod.toml" | head -n 1)
game=$(sed -n 's/^game = "\(.*\)"$/\1/p' "$here/native/horizon-mod.toml" | head -n 1)
base="bottomless-pockets-horizon"
suffix="$version+mc$game"
dist="$here/dist"
mkdir -p "$dist"

what=${1:-all}

if [ "$what" = all ] || [ "$what" = native ]; then
	# The native package is its source folder: packing compiles nothing.
	(cd "$here/native" && cargo horizon-mod build)
	cp "$here/native/target/horizon-mod/bottomless_pockets.hmod" "$dist/$base-native-$suffix.hmod"
fi

if [ "$what" = all ] || [ "$what" = wasm ]; then
	# The wasm package carries the sources it was built from: stage native/src and assets
	# beside wasm/'s manifests, then build mod.wasm there.
	stage="$here/target/wasm-package"
	mkdir -p "$stage"
	rm -rf "$stage/src" "$stage/assets"
	cp -R "$here/native/src" "$here/native/assets" "$stage/"
	cp "$here/native/icon.png" "$here/wasm/Cargo.toml" "$here/wasm/horizon-mod.toml" "$stage/"
	(cd "$stage" && cargo horizon-mod build --wasm)
	cp "$stage/target/horizon-mod/bottomless_pockets.hmod" "$dist/$base-wasm-$suffix.hmod"
fi

ls -l "$dist"
