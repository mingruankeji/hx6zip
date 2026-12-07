#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ "$(dpkg --print-architecture)" != amd64 ]]; then
    printf 'DEB packaging currently supports amd64 only.\n' >&2
    exit 1
fi

for tool in cargo dpkg dpkg-deb dpkg-shlibdeps; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Required tool not found: %s\n' "$tool" >&2
        exit 1
    fi
done

cargo build --release --locked --manifest-path "$ROOT/Cargo.toml"
BINARY="${CARGO_TARGET_DIR:-$ROOT/target}/release/hx6zip"
if [[ ! -x "$BINARY" ]]; then
    printf 'Build did not produce an executable: %s\n' "$BINARY" >&2
    exit 1
fi

VERSION="$(awk -F '"' '/^version = "/ { print $2; exit }' "$ROOT/Cargo.toml")"
if [[ -z "$VERSION" ]] || ! dpkg --validate-version "$VERSION"; then
    printf 'Invalid package version in Cargo.toml: %s\n' "$VERSION" >&2
    exit 1
fi

WORK="$(mktemp -d "${TMPDIR:-/tmp}/hx6zip-deb.XXXXXX")"
trap 'rm -rf -- "$WORK"' EXIT
PKG="$WORK/debian/hx6zip"
mkdir -p "$PKG/DEBIAN"
cat > "$WORK/debian/control" <<'EOF'
Source: hx6zip
Section: utils
Priority: optional
Maintainer: Hx6Zip contributors
Standards-Version: 4.5.0

Package: hx6zip
Architecture: amd64
Description: desktop archive manager
EOF
install -Dm755 "$BINARY" "$PKG/usr/bin/hx6zip"
SHLIBS="$(cd "$WORK" && dpkg-shlibdeps -O -e debian/hx6zip/usr/bin/hx6zip)"
SHLIBS="${SHLIBS#shlibs:Depends=}"
if [[ -z "$SHLIBS" ]]; then
    printf 'Could not determine shared-library dependencies.\n' >&2
    exit 1
fi

install -Dm644 "$ROOT/installer/linux/hx6zip.desktop" "$PKG/usr/share/applications/hx6zip.desktop"
install -Dm644 "$ROOT/installer/linux/hx6zip.png" "$PKG/usr/share/icons/hicolor/512x512/apps/hx6zip.png"
install -Dm644 "$ROOT/installer/linux/hx6zip-create.conf" "$PKG/usr/share/applications/context-menus/hx6zip-create.conf"
install -Dm644 "$ROOT/installer/linux/hx6zip-extract.conf" "$PKG/usr/share/applications/context-menus/hx6zip-extract.conf"
install -Dm644 "$ROOT/LICENSE" "$PKG/usr/share/doc/hx6zip/copyright"
install -Dm644 "$ROOT/THIRD_PARTY_NOTICES.txt" "$PKG/usr/share/doc/hx6zip/THIRD_PARTY_NOTICES.txt"
cat > "$PKG/DEBIAN/control" <<EOF
Package: hx6zip
Version: $VERSION
Architecture: amd64
Maintainer: Hx6Zip contributors
Section: utils
Priority: optional
Depends: $SHLIBS, libgl1, libegl1, libgl1-mesa-dri, libvulkan1, libwayland-client0, libwayland-cursor0, xdg-utils
Description: Desktop archive manager
 Hx6Zip manages common archive formats and includes Deepin file manager actions.
EOF

OUTPUT_DIR="$ROOT/dist/linux"
OUTPUT="$OUTPUT_DIR/hx6zip_${VERSION}_amd64.deb"
mkdir -p "$OUTPUT_DIR"
dpkg-deb --root-owner-group --build "$PKG" "$OUTPUT"
printf 'Created %s\n' "$OUTPUT"
