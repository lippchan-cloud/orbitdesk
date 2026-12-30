#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release --locked
mkdir -p dist
stage="$(mktemp -d "$PWD/dist/OrbitBuild.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/OrbitDesk.app"
iconset="$stage/OrbitDesk.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"
install -m755 "$CARGO_TARGET_DIR/release/orbitdesk" "$app/Contents/MacOS/orbitdesk"
cp native/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
xcrun swift native/Icon.swift "$iconset"
iconutil -c icns "$iconset" -o "$app/Contents/Resources/OrbitDesk.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
zip="OrbitDesk-macOS-$(uname -m).zip"
ditto -c -k --keepParent "$app" "$stage/$zip"
mv "$stage/$zip" "dist/$zip"
ditto "$app" dist/OrbitDesk.app
codesign --verify --strict dist/OrbitDesk.app
(cd dist && shasum -a 256 "$zip" > "$zip.sha256")
echo "dist/$zip"
