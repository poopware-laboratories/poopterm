#!/usr/bin/env bash
# Attach the iOS app to the draft release scripts/release.sh left, then
# publish the release. Runs on macOS, from the release's tag, once
# release.sh, release-arm64.sh and release-armhf.sh have attached the Debian
# and RPM packages on Linux:
#
#   scripts/release-ios.sh VERSION
#
# The app is unsigned (ad hoc): AltStore, SideStore or Sideloadly sign it
# with the user's own Apple ID when they install it.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:?usage: scripts/release-ios.sh VERSION}
: "${GH_REPO:?}" "${GH_TOKEN:?}"
# The app carries the checkout's version, which must be the release's.
checked=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
if [[ "$checked" != "$version" ]]; then
  echo "the checkout is ${checked}, not the release ${version}" >&2
  exit 1
fi
releases=$(mktemp)
clean_up() { local status=$?; rm -f "$releases"; exit "$status"; }
trap clean_up EXIT
gh api "repos/${GH_REPO}/releases?per_page=100" > "$releases"
read -r state deb rpm ipa arm64 armhf < <(python3 scripts/release.py --state "$version" < "$releases")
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
if [[ $deb == no || $rpm == no ]]; then
  echo "v${version} lacks its Linux packages; rerun the release job first." >&2
  exit 1
fi
if [[ $arm64 == no ]]; then
  echo "v${version} lacks its arm64 package; rerun the release-arm job first." >&2
  exit 1
fi
if [[ $armhf == no ]]; then
  echo "v${version} lacks its armhf package; rerun the release-armhf job first." >&2
  exit 1
fi
# A rerun after the upload, if publishing failed, only publishes.
if [[ $ipa == no ]]; then
  ios/bundle-ipa.sh
  mkdir -p dist
  app="dist/Poopterm-${version}.ipa"
  cp target/ios/Poopterm.ipa "$app"
  gh release upload "v${version}" "$app" --clobber
fi
gh release edit "v${version}" --draft=false
echo "v${version} is published with its iOS app."
