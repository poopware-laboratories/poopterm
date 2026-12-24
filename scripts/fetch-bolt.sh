#!/usr/bin/env bash
# Puts llvm-bolt and merge-fdata, from LLVM's own release, in DIRECTORY/bin:
#
#   scripts/fetch-bolt.sh DIRECTORY
#
# For the packages' containers: Ubuntu 22.04 has no BOLT that knows rustc's
# LLVM. The archive is over a gigabyte and is not kept; the four files taken
# from it are, and a second run with the same version does nothing.
#
# The version follows rustc's LLVM (`rustc -vV`): move it, with both
# checksums, when rust-toolchain.toml moves to a new major version.
set -euo pipefail

version=23.1.7
directory=${1:?usage: scripts/fetch-bolt.sh DIRECTORY}
case $(uname -m) in
x86_64)
	name=LLVM-$version-Linux-X64
	sum=bfee2ae6c504a25959214f4af7bfaa7e29b4aaef54f98f59daa3385449c5baf0
	;;
aarch64)
	name=LLVM-$version-Linux-ARM64
	sum=c857d14fc85529a275f37299592886b6e15054200c33694527a07f34fc216260
	;;
*)
	echo "fetch-bolt.sh: LLVM has no BOLT for $(uname -m)" >&2
	exit 1
	;;
esac

if [[ -f $directory/version && $(<"$directory/version") == "$name" ]]; then
	echo "fetch-bolt.sh: $name is already in $directory"
	exit 0
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl --proto '=https' --tlsv1.2 -fsSL --retry 3 -o "$work/llvm.tar.zst" \
	"https://github.com/llvm/llvm-project/releases/download/llvmorg-$version/$name.tar.zst"
echo "$sum  $work/llvm.tar.zst" | sha256sum -c
mkdir -p "$directory"
# llvm-bolt finds its run-time library beside it, in ../lib. LLVM packs with
# a larger window than zstd accepts unasked.
zstd -dc --long=30 "$work/llvm.tar.zst" | tar -xf - -C "$directory" --strip-components=1 \
	"$name/bin/llvm-bolt" "$name/bin/merge-fdata" "$name/lib/libbolt_rt_instr.a" "$name/lib/libbolt_rt_hugify.a"
"$directory/bin/llvm-bolt" --version
echo "$name" >"$directory/version"
