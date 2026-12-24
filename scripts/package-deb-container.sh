#!/usr/bin/env bash
# Build the amd64 or arm64 Debian package in an Ubuntu 22.04 container, then
# install and run it on Debian 13:
#
#   scripts/package-deb-container.sh amd64          # a plain release build (pull requests)
#   scripts/package-deb-container.sh arm64 dist     # what releases ship: PGO, and BOLT on amd64
#
# Needs docker (or DOCKER=podman) on a machine of that architecture. Linked
# on the runners' own, newer Ubuntu, the package would need a glibc that
# Debian 12 lacks; the container's works there. The binary is left at
# target/release/poopterm, for scripts/package-rpm.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

docker=${DOCKER:-docker}

if [[ ${1:-} == --inside ]]; then
	# In the container, as root.
	export DEBIAN_FRONTEND=noninteractive
	apt-get update -q
	apt-get install -qy --no-install-recommends ca-certificates curl gcc libc6-dev pkg-config \
		libx11-dev libxkbcommon-dev libwayland-dev dpkg-dev ncurses-bin python3 zstd
	curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup.sh
	sh /tmp/rustup.sh -y --default-toolchain none --profile minimal
	# shellcheck source=/dev/null
	. "$HOME/.cargo/env"
	rustup toolchain install --profile minimal
	if [[ ${2:-release} == dist ]]; then
		rustup component add llvm-tools
		# An X server, what Poopterm opens a window with, and Mesa's software
		# GPU: training uses the terminal in a real window.
		apt-get install -qy --no-install-recommends xvfb libxtst6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 \
			libxkbcommon-x11-0 libvulkan1 mesa-vulkan-drivers
		# Without BOLT, dist ships the PGO build and warns; on arm64 it never
		# uses BOLT, and says why.
		if [[ $(uname -m) == x86_64 ]] && bash scripts/fetch-bolt.sh target/bolt-tools; then
			export PATH="$PWD/target/bolt-tools/bin:$PATH"
		fi
		python3 scripts/pgo.py dist
	else
		cargo build --release --locked
	fi
	bash scripts/package-deb.sh
	exit
fi

arch=${1:-}
build=${2:-release}
case $arch in
amd64 | arm64) ;;
*)
	echo "package-deb-container.sh: unknown architecture: $arch (amd64 or arm64)" >&2
	exit 2
	;;
esac
case $build in
release | dist) ;;
*)
	echo "package-deb-container.sh: unknown build: $build (release or dist)" >&2
	exit 2
	;;
esac

# Made here, so it belongs to us and not to the container's root.
mkdir -p dist
"$docker" run --rm --platform "linux/$arch" -e CARGO_INCREMENTAL=0 -v "$PWD:/poopterm" -w /poopterm \
	ubuntu:22.04 bash scripts/package-deb-container.sh --inside "$build"

shopt -s nullglob
debs=(dist/poopterm_*-1_"$arch".deb)
if ((${#debs[@]} != 1)); then
	echo "package-deb-container.sh: expected one $arch package in dist/, found ${#debs[@]}" >&2
	exit 1
fi

# A clean Debian 13, with nothing but what the package's own dependencies
# bring: apt refuses it if they cannot be met, and the binary must start.
# shellcheck disable=SC2016 # expanded in the container
"$docker" run --rm --platform "linux/$arch" -v "$PWD/dist:/dist:ro" debian:13 sh -euc '
	apt-get update -q
	apt-get install -qy --no-install-recommends "/$1"
	test "$(poopterm --version)" = "poopterm $(dpkg-query -W -f "\${Version}" poopterm | sed "s/-1\$//")"
	poopterm --version
	infocmp xterm-poopterm >/dev/null
' sh "${debs[0]}"
echo "${debs[0]} installs and runs on Debian 13."
