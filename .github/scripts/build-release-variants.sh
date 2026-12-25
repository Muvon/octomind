#!/bin/sh
# Build every release variant for one target and copy each binary to
# variants/<archive name>/. The builds share one target dir, so dependencies compile
# once; only the octomind crate and its link-time optimization repeat per variant.
#
#   octomind           default features: interactive terminal UI and WebSocket server
#   octomind-headless  no terminal UI, no WebSocket server: `run --format`, workflows, ACP
#   octomind-server    headless plus `octomind server`
#
# The full build keeps the plain name because installers and binstall fetch it. The
# binary is called octomind in every archive.
#
# Usage: .github/scripts/build-release-variants.sh <target-triple>
# Toolchain flags (RUSTFLAGS, ORT_LIB_LOCATION, ...) come from the environment.
set -eu

target=$1
case "$target" in
	*windows*) bin=octomind.exe ;;
	*) bin=octomind ;;
esac

for variant in octomind octomind-headless octomind-server; do
	case "$variant" in
		octomind) features="" ;;
		octomind-headless) features="--no-default-features" ;;
		octomind-server) features="--no-default-features --features server" ;;
	esac
	# $features is unquoted on purpose: it holds zero or more separate flags.
	cargo build --release --target "$target" $features
	mkdir -p "variants/$variant"
	cp "target/$target/release/$bin" "variants/$variant/$bin"
done
