#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
LINUXDEPLOY="${LINUXDEPLOY:-linuxdeploy}"
APPIMAGETOOL="${APPIMAGETOOL:-appimagetool}"

if [[ "$(uname -m)" != "x86_64" ]]; then
    printf 'AppImage packaging currently supports x86_64 only.\n' >&2
    exit 1
fi

for tool in cargo "$LINUXDEPLOY" "$APPIMAGETOOL"; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Required tool not found: %s\n' "$tool" >&2
        exit 1
    fi
done

cargo build --release --locked --manifest-path "$ROOT/Cargo.toml"
BINARY="$ROOT/target/release/hx6zip"
if [[ ! -x "$BINARY" ]]; then
    printf 'Build did not produce an executable: %s\n' "$BINARY" >&2
    exit 1
fi

VERSION="$(awk -F '"' '/^version = "/ { print $2; exit }' "$ROOT/Cargo.toml")"
if [[ -z "$VERSION" ]]; then
    printf 'Could not read the package version from Cargo.toml.\n' >&2
    exit 1
fi

APPDIR="$(mktemp -d "${TMPDIR:-/tmp}/hx6zip-appdir.XXXXXX")"
trap 'rm -rf "$APPDIR"' EXIT

"$LINUXDEPLOY" \
    --appdir "$APPDIR" \
    --executable "$BINARY" \
    --desktop-file "$ROOT/installer/linux/hx6zip.desktop" \
    --icon-file "$ROOT/installer/linux/hx6zip.png"

install -Dm644 "$ROOT/THIRD_PARTY_NOTICES.txt" \
    "$APPDIR/usr/share/doc/hx6zip/THIRD_PARTY_NOTICES.txt"

OUTPUT_DIR="$ROOT/dist/linux"
OUTPUT="$OUTPUT_DIR/Hx6Zip-$VERSION-x86_64.AppImage"
mkdir -p "$OUTPUT_DIR"
"$APPIMAGETOOL" "$APPDIR" "$OUTPUT"
printf 'Created %s\n' "$OUTPUT"
