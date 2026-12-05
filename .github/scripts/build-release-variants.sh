#!/bin/sh
# Build every release variant for one target and copy each binary to
# variants/<variant>/. The builds share one target dir, so dependencies compile
# once; only the octomind crate and its link-time optimization repeat per variant.
#
#   full      default features: interactive terminal UI and WebSocket server
#   headless  no terminal UI, no WebSocket server: `run --format`, workflows, ACP
#   server    headless plus `octomind server`
#
# Usage: .github/scripts/build-release-variants.sh <target-triple>
# Toolchain flags (RUSTFLAGS, ORT_LIB_LOCATION, ...) come from the environment.
set -eu

target=$1
case "$target" in
	*windows*) bin=octomind.exe ;;
	*) bin=octomind ;;
esac

for variant in full headless server; do
	case "$variant" in
		full) features="" ;;
		headless) features="--no-default-features" ;;
		server) features="--no-default-features --features server" ;;
	esac
	# $features is unquoted on purpose: it holds zero or more separate flags.
	cargo build --release --target "$target" $features
	mkdir -p "variants/$variant"
	cp "target/$target/release/$bin" "variants/$variant/$bin"
done
