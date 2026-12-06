#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "This script must be run on macOS with Xcode command line tools." >&2
    exit 1
fi

root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
if [[ -z "$version" ]]; then
    echo "Unable to determine the package version from Cargo.toml." >&2
    exit 1
fi

target_dir="${CARGO_TARGET_DIR:-$root/target}"
app="$root/dist/macos/Hx6Zip.app"
iconset="$target_dir/macos/Hx6Zip.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"

cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin
lipo -create \
    "$target_dir/aarch64-apple-darwin/release/hx6zip" \
    "$target_dir/x86_64-apple-darwin/release/hx6zip" \
    -output "$app/Contents/MacOS/hx6zip"

for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/hx6zip.png \
        --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" assets/hx6zip.png \
        --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Hx6Zip.icns"
mkdir -p "$app/Contents/Resources/FinderActions"
cp installer/macos/install-finder-actions.sh installer/macos/finder-action.sh \
    installer/macos/finder-workflow.plist installer/macos/finder-service.plist \
    installer/macos/ServicesMenu.strings installer/macos/ServicesMenu.en.strings \
    "$app/Contents/Resources/FinderActions/"
cp installer/macos/Info.plist "$app/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$app/Contents/Info.plist"
codesign --force --sign - "$app"
echo "Built $app"
