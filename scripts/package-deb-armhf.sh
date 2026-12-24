#!/usr/bin/env bash
# Build the 32-bit ARM (armhf) Debian package, then install and run it on
# Debian 13 as a CPU without NEON:
#
#   scripts/package-deb-armhf.sh
#
# Needs docker (or DOCKER=podman) on an arm64 machine that can run 32-bit
# programs, itself or through qemu (scripts/qemu-arm.sh). An arm64 container
# cross-compiles, since rustc under qemu would take hours; an armhf one packs
# the binary. Both have the other packages' older glibc.
#
# Debian's armhf needs no NEON, and neither does this package: rustc's armv7
# target and gcc's default leave it out. No PGO: scripts/pgo.py builds for
# the machine it runs on.
set -euo pipefail
cd "$(dirname "$0")/.."

docker=${DOCKER:-docker}
target=armv7-unknown-linux-gnueabihf
binary=target/$target/release/poopterm

case ${1:-} in
'') ;;
--inside)
	# In the arm64 container, as root.
	export DEBIAN_FRONTEND=noninteractive
	dpkg --add-architecture armhf
	apt-get update -q
	apt-get install -qy --no-install-recommends ca-certificates curl gcc libc6-dev pkg-config \
		gcc-arm-linux-gnueabihf libc6-dev-armhf-cross \
		libx11-dev:armhf libxkbcommon-dev:armhf libwayland-dev:armhf
	curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup.sh
	sh /tmp/rustup.sh -y --default-toolchain none --profile minimal
	# shellcheck source=/dev/null
	. "$HOME/.cargo/env"
	rustup toolchain install --profile minimal
	rustup target add "$target"
	export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc
	export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR=/usr/lib/arm-linux-gnueabihf/pkgconfig:/usr/share/pkgconfig
	cargo build --release --locked --target "$target"
	# The linker merges what every object, C or Rust, was compiled for.
	# Disassembling the stripped binary instead finds NEON that is not there:
	# constants, and Thumb code read as ARM.
	attributes=$(arm-linux-gnueabihf-readelf -A "$binary")
	if [[ $attributes != *'Tag_FP_arch: VFPv3-D16'* || $attributes == *Tag_Advanced_SIMD_arch* ]]; then
		echo "package-deb-armhf.sh: the binary needs more than VFPv3-D16:" >&2
		echo "$attributes" >&2
		exit 1
	fi
	exit
	;;
--pack)
	# In the armhf container, as root.
	export DEBIAN_FRONTEND=noninteractive
	apt-get update -q
	apt-get install -qy --no-install-recommends dpkg-dev ncurses-bin
	bash scripts/package-deb.sh "$binary"
	exit
	;;
*)
	echo "package-deb-armhf.sh: unknown argument: $1" >&2
	exit 2
	;;
esac

"$docker" run --rm --platform linux/arm64 -e CARGO_INCREMENTAL=0 -v "$PWD:/poopterm" -w /poopterm \
	ubuntu:22.04 bash scripts/package-deb-armhf.sh --inside
"$docker" run --rm --platform linux/arm/v7 -v "$PWD:/poopterm" -w /poopterm \
	ubuntu:22.04 bash scripts/package-deb-armhf.sh --pack

shopt -s nullglob
debs=(dist/poopterm_*-1_armhf.deb)
if ((${#debs[@]} != 1)); then
	echo "package-deb-armhf.sh: expected one armhf package in dist/, found ${#debs[@]}" >&2
	exit 1
fi

# A clean Debian 13, with nothing but what the package's own dependencies
# bring: apt refuses it if they cannot be met, and the binary must start and
# run the benchmark's parsing, drawing and decoding. Under qemu the CPU is a
# Cortex-A9 without NEON, so any NEON instruction is an illegal one.
# shellcheck disable=SC2016 # expanded in the container
"$docker" run --rm --platform linux/arm/v7 -e QEMU_CPU=cortex-a9,neon=off,vfp-d32=off \
	-v "$PWD/dist:/dist:ro" debian:13 sh -euc '
	apt-get update -q
	apt-get install -qy --no-install-recommends "/$1"
	test "$(poopterm --version)" = "poopterm $(dpkg-query -W -f "\${Version}" poopterm | sed "s/-1\$//")"
	poopterm --version
	poopterm --benchmark --repeat 1 --kib 64 >/dev/null
	infocmp xterm-poopterm >/dev/null
' sh "${debs[0]}"
echo "${debs[0]} installs and runs on Debian 13, without NEON."
