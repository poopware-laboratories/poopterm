#!/bin/sh
# Builds Poopterm for the iOS simulator as an app bundle, with the command
# frameworks (ios/commands/build.sh) under Poopterm.app/Frameworks, where the
# in-process shell finds them on $PATH:
#
#   ios/bundle-sim.sh && xcrun simctl install booted target/ios-sim/Poopterm.app
#
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
cd "$root"
# The ported programs' sources (ios/ports/sources), downloaded once and
# checked by SHA-256; folders of your own in target/ios-ports are kept.
python3 -I "$here/ports/fetch.py"
cargo build --target aarch64-apple-ios-sim
"$here/commands/build.sh" iphonesimulator
app=target/ios-sim/Poopterm.app
rm -rf "$app"
mkdir -p "$app/Frameworks"
"$here/terminfo.sh" "$app/terminfo" >/dev/null
# The icon (assets/icon.icon), and the Info.plist keys that name it.
mkdir -p target/ios-sim/icon
xcrun actool assets/icon.icon --compile "$app" --platform iphonesimulator \
	--minimum-deployment-target 17.0 --app-icon icon --target-device iphone \
	--target-device ipad --output-partial-info-plist target/ios-sim/icon/partial.plist >/dev/null
python3 -I "$here/merge_plist.py" "$here/Info.plist" target/ios-sim/icon/partial.plist "$app/Info.plist"
# The version the app shows is the one being built (Cargo.toml).
plutil -replace CFBundleShortVersionString -string "$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)" "$app/Info.plist"
# Built against the current SDK: the app adopts the scene lifecycle iOS 27
# requires (src/ios_scene.rs), so it resizes as a modern app.
cp target/aarch64-apple-ios-sim/debug/poopterm "$app/Poopterm"
chmod +x "$app/Poopterm"
# Packages built for the simulator (ios/packages/build.sh iphonesimulator)
# go in too, as the IPA carries its own.
base=target/ios-packages/iphonesimulator/base
for command in target/ios-commands/iphonesimulator/* target/ios-packages/work-iphonesimulator/*/bin/*; do
	[ -f "$command" ] || continue
	# Only the base packages: the others come from `pkg install`.
	case $command in
	*/work-iphonesimulator/*)
		package=$(basename "$(dirname "$(dirname "$command")")")
		[ -f "$base" ] && ! grep -qx "$package" "$base" && continue
		;;
	esac
	name=$(basename "$command")
	framework="$app/Frameworks/$name.framework"
	mkdir -p "$framework"
	cp "$command" "$framework/$name"
	cat >"$framework/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
	<key>CFBundleExecutable</key><string>$name</string>
	<key>CFBundleIdentifier</key><string>labs.poopterm.command.$name</string>
	<key>CFBundleName</key><string>$name</string>
	<key>CFBundlePackageType</key><string>FMWK</string>
	<key>CFBundleVersion</key><string>1</string>
	<key>MinimumOSVersion</key><string>17.0</string>
</dict></plist>
PLIST
	codesign --force --sign - "$framework" 2>/dev/null
done
# The packages' data (tcc's headers, FIGlet's fonts), where the app looks
# (Poopterm.app/<folder>, DATA_DIRS in src/inproc).
for data in target/ios-packages/work-iphonesimulator/*/share/*/; do
	[ -d "$data" ] && [ "$(basename "$data")" != doc ] || continue
	package=$(basename "$(dirname "$(dirname "$data")")")
	[ -f "$base" ] && ! grep -qx "$package" "$base" && continue
	rm -rf "${app:?}/$(basename "$data")"
	cp -R "$data" "$app/$(basename "$data")"
done
codesign --force --sign - "$app" 2>/dev/null
echo "built $app with $(find "$app/Frameworks" -name '*.framework' -type d | wc -l | tr -d ' ') command frameworks"
