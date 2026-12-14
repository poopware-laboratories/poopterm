#!/usr/bin/env bash
# Attach the armhf Debian package to the draft release scripts/release.sh
# left. Runs on arm64 Linux, from the release's tag, after release.sh,
# beside release-arm64.sh, and before scripts/release-ios.sh, which publishes
# the release:
#
#   scripts/release-armhf.sh VERSION
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:?usage: scripts/release-armhf.sh VERSION}
: "${GH_REPO:?}" "${GH_TOKEN:?}"
# The package carries the checkout's version, which must be the release's.
checked=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
if [[ "$checked" != "$version" ]]; then
  echo "the checkout is ${checked}, not the release ${version}" >&2
  exit 1
fi
releases=$(mktemp)
clean_up() { local status=$?; rm -f "$releases"; exit "$status"; }
trap clean_up EXIT
gh api "repos/${GH_REPO}/releases?per_page=100" > "$releases"
read -r state _ _ _ _ armhf < <(python3 scripts/release.py --state "$version" < "$releases")
case $state in
none)
  echo "v${version} has no release yet; scripts/release.sh makes it." >&2
  exit 1
  ;;
published)
  # Immutable: a published release takes no new assets.
  echo "v${version} is already published."
  exit 0
  ;;
esac
if [[ $armhf == yes ]]; then
  echo "v${version} already holds its armhf package."
  exit 0
fi
# Builds the package and tries it on Debian 13, so a broken one is never attached.
bash scripts/package-deb-armhf.sh
deb="dist/poopterm_${version}-1_armhf.deb"
if [[ ! -f "$deb" ]]; then
  echo "expected ${deb}, which the build did not make" >&2
  exit 1
fi
gh release upload "v${version}" "$deb" --clobber
echo "v${version} holds its armhf package; scripts/release-ios.sh publishes it."
