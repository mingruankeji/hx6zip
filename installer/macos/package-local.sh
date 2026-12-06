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

bash installer/macos/build.sh
work="$(mktemp -d "${TMPDIR:-/tmp}/hx6zip-package.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/root/Applications"
ditto dist/macos/Hx6Zip.app "$work/root/Applications/Hx6Zip.app"
mkdir "$work/scripts"
cp installer/macos/pkg-postinstall.sh "$work/scripts/postinstall"
cp installer/macos/pkg-console-user.sh "$work/scripts/"
chmod 755 "$work/scripts/postinstall"
pkgbuild --analyze --root "$work/root" "$work/components.plist"
plutil -replace 0.BundleIsRelocatable -bool NO "$work/components.plist"
plutil -replace 0.BundleOverwriteAction -string upgrade "$work/components.plist"
pkg="dist/macos/Hx6Zip-${version}-macos-local.pkg"
pkgbuild --root "$work/root" --component-plist "$work/components.plist" --scripts "$work/scripts" \
    --install-location / --identifier com.mingruankeji.hx6zip.pkg \
    --version "$version" "$pkg"
echo "Built $pkg (ad-hoc signed app; unsigned, unnotarized installer)"
bash installer/macos/package-uninstall.sh
