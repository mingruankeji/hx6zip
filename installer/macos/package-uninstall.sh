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

work="$(mktemp -d "${TMPDIR:-/tmp}/hx6zip-uninstall.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/scripts/FinderActions" "$work/resources" dist/macos
cp installer/macos/pkg-uninstall.sh "$work/scripts/postinstall"
chmod 755 "$work/scripts/postinstall"
cp installer/macos/pkg-console-user.sh "$work/scripts/"
cp installer/macos/install-finder-actions.sh installer/macos/finder-action.sh \
    installer/macos/finder-workflow.plist installer/macos/finder-service.plist \
    installer/macos/ServicesMenu.strings installer/macos/ServicesMenu.en.strings \
    "$work/scripts/FinderActions/"
cp installer/macos/uninstall-welcome.txt "$work/resources/"
pkgbuild --nopayload --scripts "$work/scripts" \
    --identifier com.mingruankeji.hx6zip.uninstall --version "$version" \
    "$work/Hx6ZipUninstallComponent.pkg"
pkg="dist/macos/Hx6Zip-${version}-macos-uninstall.pkg"
productbuild --distribution installer/macos/uninstall-distribution.xml \
    --package-path "$work" --resources "$work/resources" "$pkg"
echo "Built $pkg (unsigned, unnotarized uninstaller)"
