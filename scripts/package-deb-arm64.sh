#!/usr/bin/env bash
# Build the arm64 Debian package in an Ubuntu 22.04 container, then install
# and run it on Debian 13:
#
#   scripts/package-deb-arm64.sh          # a plain release build (pull requests)
#   scripts/package-deb-arm64.sh dist     # the PGO build releases ship
#
# Needs docker (or DOCKER=podman) on an arm64 machine. Linked on the arm64
# runners' own Ubuntu 24.04, the package would need glibc 2.39, which
# Debian 12 lacks; the container has the amd64 package's older glibc.
set -euo pipefail
cd "$(dirname "$0")/.."

build=${1:-release}
docker=${DOCKER:-docker}

case $build in
release | dist) ;;
--inside)
	# In the container, as root.
	export DEBIAN_FRONTEND=noninteractive
	apt-get update -q
	apt-get install -qy --no-install-recommends ca-certificates curl gcc libc6-dev pkg-config \
		libx11-dev libxkbcommon-dev libwayland-dev dpkg-dev ncurses-bin
	curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup.sh
	sh /tmp/rustup.sh -y --default-toolchain none --profile minimal
	# shellcheck source=/dev/null
	. "$HOME/.cargo/env"
	rustup toolchain install --profile minimal
	if [[ ${2:-release} == dist ]]; then
		rustup component add llvm-tools
		bash scripts/pgo.sh dist
	else
		cargo build --release --locked
	fi
	bash scripts/package-deb.sh
	exit
	;;
*)
	echo "package-deb-arm64.sh: unknown build: $build (release or dist)" >&2
	exit 2
	;;
esac

"$docker" run --rm --platform linux/arm64 -e CARGO_INCREMENTAL=0 -v "$PWD:/poopterm" -w /poopterm \
	ubuntu:22.04 bash scripts/package-deb-arm64.sh --inside "$build"

shopt -s nullglob
debs=(dist/poopterm_*-1_arm64.deb)
if ((${#debs[@]} != 1)); then
	echo "package-deb-arm64.sh: expected one arm64 package in dist/, found ${#debs[@]}" >&2
	exit 1
fi

# A clean Debian 13, with nothing but what the package's own dependencies
# bring: apt refuses it if they cannot be met, and the binary must start.
# shellcheck disable=SC2016 # expanded in the container
"$docker" run --rm --platform linux/arm64 -v "$PWD/dist:/dist:ro" debian:13 sh -euc '
	apt-get update -q
	apt-get install -qy --no-install-recommends "/$1"
	test "$(poopterm --version)" = "poopterm $(dpkg-query -W -f "\${Version}" poopterm | sed "s/-1\$//")"
	poopterm --version
	infocmp xterm-poopterm >/dev/null
' sh "${debs[0]}"
echo "${debs[0]} installs and runs on Debian 13."
