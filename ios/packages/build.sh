#!/bin/sh
# Builds Poopterm packages: each a tar.gz of command libraries in bin/
# (and, for ports, their license in share/doc/<name>/),
# built from source like the bundled commands (ios/commands/build.sh), and
# an index listing each with its version, SHA-256, size and summary, for
# `pkg source` to point at.
#
#   ios/packages/build.sh [iphonesimulator|iphoneos|macosx] [package...]
#
# Output: target/ios-packages/<sdk>/{index,<name>-<version>.tar.gz}.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
sdk=${1:-iphonesimulator}
[ $# -gt 0 ] && shift
out="$root/target/ios-packages/$sdk"
work="$root/target/ios-packages/work-$sdk"
mkdir -p "$out"

# name|version|commands (name:directory, or "port": ios/packages/<name>/
# build.sh builds it; version "source" reads the version from its source).
# jot and hexdump, packages once, are bundled with the app now.
packages="
fastfetch|source|port|Show system information beside a logo
curl|8.11.1|port|Transfer data from or to URLs (HTTPS through the system)
git|2.47.1|port|Version control on local repositories
jq|1.7.1|port|Query and reshape JSON
lua|5.4.7|port|The Lua language
sqlite3|3.47.2|port|SQLite databases from the command line
tree|2.2.1|port|List directories as a tree
nano|8.7|port|Full-screen text editor
dropbear|2026.94|port|ssh client and key tool (ssh, dropbearkey)
bzip2|1.0.8|port|bzip2 compression (bzip2, bunzip2, bzcat)
zip|3.0|port|Make zip archives
unzip|6.0|port|Extract and list zip archives (unzip, zipinfo)
tcc|0.9.28rc|port|C compiler that runs programs in memory (tcc -run file.c)
make|4.4.1|port|Build programs from a Makefile
xz|5.8.1|port|xz and lzma compression (xz, -d to decompress)
zstd|1.5.7|port|Zstandard compression, fast at every level
file|5.46|port|Tell what kind of data a file holds
nnn|5.1|port|A fast file manager for the terminal
vim|9.1.1000|port|The Vim text editor
cpufetch|1.06|port|Show the CPU beside its maker's logo
cmatrix|2.0|port|Falling characters, as in the films
sl|5.02|port|A steam locomotive for those who mistype ls
figlet|2.2.5|port|Large letters made of ordinary ones
lolcat|1.5|port|Rainbow-coloured cat
nyancat|1.5.2|port|Nyan Cat, animated in the terminal
ncdu|1.22|port|See what fills the disk, folder by folder
"

# Packages the IPA leaves out: `pkg install` gets them from the packages
# release (ios/packages/release.sh), the rest ship with every IPA. The
# list of those is written to <sdk>/base, for ios/bundle-ipa.sh.
downloads="cpufetch cmatrix sl figlet lolcat nyancat ncdu"
echo "$packages" | while IFS='|' read -r name _; do
	[ -n "$name" ] || continue
	printf ' %s ' "$downloads" | grep -q " $name " || echo "$name"
done >"$out/base"
printf '%s\n' $downloads >"$out/downloads"

wanted=${*:-}
index="$out/index.new"
echo "# Poopterm packages for $sdk" >"$index"
# Building some packages keeps the others' entries.
if [ -n "$wanted" ] && [ -f "$out/index" ]; then
	grep -v '^#' "$out/index" | while read -r listed rest; do
		printf ' %s ' "$wanted" | grep -q " $listed " || echo "$listed $rest"
	done >>"$index"
fi
echo "$packages" | while IFS='|' read -r name version commands summary; do
	[ -n "$name" ] || continue
	if [ -n "$wanted" ] && ! printf ' %s ' "$wanted" | grep -q " $name "; then
		continue
	fi
	rm -rf "${work:?}/$name"
	mkdir -p "$work/$name/bin"
	if [ "$commands" = port ]; then
		"$here/$name/build.sh" "$sdk" "$work/$name/bin/$name" >/dev/null
	else
		POOPTERM_COMMANDS_OUT="$work/$name/bin" POOPTERM_COMMANDS_LIST="$commands" \
			"$root/ios/commands/build.sh" "$sdk" >/dev/null
	fi
	if [ "$version" = source ]; then
		version=$(sed -n 's/^ *VERSION \([0-9.]*\).*/\1/p' "$root/target/ios-ports/$name/CMakeLists.txt" | head -1)
	fi
	archive="$name-$version.tar.gz"
	COPYFILE_DISABLE=1 tar -czf "$out/$archive" -C "$work/$name" .
	hash=$(shasum -a 256 "$out/$archive" | cut -d' ' -f1)
	size=$(wc -c <"$out/$archive" | tr -d ' ')
	echo "$name $version $hash $size $archive $summary" >>"$index"
	echo "packaged $name $version"
done
mv "$index" "$out/index"
echo "index: $out/index"
