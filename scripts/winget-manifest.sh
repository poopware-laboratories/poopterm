#!/usr/bin/env bash
# Write the winget manifests for a released Windows zip into dist/winget/.
# Usage: scripts/winget-manifest.sh VERSION ZIP
set -euo pipefail
version=${1:?usage: scripts/winget-manifest.sh VERSION ZIP}
zip=${2:?usage: scripts/winget-manifest.sh VERSION ZIP}
if [ ! -f "$zip" ]; then
  echo "no such archive: $zip" >&2
  exit 1
fi
sha=$(sha256sum "$zip" | cut -d' ' -f1)
out="dist/winget/PoopwareLaboratories/Poopterm/$version"
url="https://github.com/poopware-laboratories/poopterm/releases/download/v$version/poopterm-$version-windows-x64.zip"
mkdir -p "$out"
cat > "$out/PoopwareLaboratories.Poopterm.yaml" <<YAML
PackageIdentifier: PoopwareLaboratories.Poopterm
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.10.0
YAML
cat > "$out/PoopwareLaboratories.Poopterm.installer.yaml" <<YAML
PackageIdentifier: PoopwareLaboratories.Poopterm
PackageVersion: $version
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
  - RelativeFilePath: poopterm.exe
    PortableCommandAlias: poopterm
Installers:
  - Architecture: x64
    InstallerUrl: $url
    InstallerSha256: $sha
ManifestType: installer
ManifestVersion: 1.10.0
YAML
cat > "$out/PoopwareLaboratories.Poopterm.locale.en-US.yaml" <<YAML
PackageIdentifier: PoopwareLaboratories.Poopterm
PackageVersion: $version
PackageLocale: en-US
Publisher: Poopware Laboratories
PackageName: Poopterm
License: AGPL-3.0-or-later
LicenseUrl: https://github.com/poopware-laboratories/poopterm/blob/main/LICENSE
ShortDescription: A fast, hardware-accelerated terminal emulator written in Rust.
Description: A fast, hardware-accelerated terminal emulator written in Rust, with its own Vulkan renderer, escape-sequence parser, font engine and image decoders.
Moniker: poopterm
Tags:
  - terminal
  - terminal-emulator
  - rust
PackageUrl: https://github.com/poopware-laboratories/poopterm
PublisherUrl: https://github.com/poopware-laboratories
ManifestType: defaultLocale
ManifestVersion: 1.10.0
YAML
echo "winget manifests in $out"
