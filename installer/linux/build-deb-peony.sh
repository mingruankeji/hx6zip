#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
if [[ "$(dpkg --print-architecture)" != amd64 ]]; then
    printf 'Peony DEB packaging currently supports amd64 only.\n' >&2
    exit 1
fi

for tool in qmake make dpkg dpkg-deb dpkg-query dpkg-shlibdeps; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Required tool not found: %s\n' "$tool" >&2
        exit 1
    fi
done
PEONY_VERSION="$(dpkg-query -W -f='${Version}' libpeony-dev)"
if [[ "$PEONY_VERSION" != 3.0.* ]]; then
    printf 'This plugin must be built against Peony 3.0 development headers; found %s.\n' "$PEONY_VERSION" >&2
    exit 1
fi
QT_VERSION="$(qmake -query QT_VERSION)"
QT_ABI="qtbase-abi-${QT_VERSION//./-}"
if ! dpkg-query -W -f='${Provides}\n' libqt5core5a | grep -qw "$QT_ABI"; then
    printf 'The Qt package does not provide the expected ABI: %s\n' "$QT_ABI" >&2
    exit 1
fi
VERSION="$(awk -F '"' '/^version = "/ { print $2; exit }' "$ROOT/Cargo.toml")"
if [[ -z "$VERSION" ]] || ! dpkg --validate-version "$VERSION"; then
    printf 'Invalid package version in Cargo.toml: %s\n' "$VERSION" >&2
    exit 1
fi

WORK="$(mktemp -d "${TMPDIR:-/tmp}/hx6zip-peony-deb.XXXXXX")"
trap 'rm -rf -- "$WORK"' EXIT
PKG="$WORK/debian/hx6zip-peony"
mkdir -p "$WORK/build" "$PKG/DEBIAN"
(cd "$WORK/build" && qmake "$ROOT/installer/linux/peony/hx6zip-peony.pro" && make -j"${JOBS:-2}")
PLUGIN="$WORK/build/libhx6zip-peony.so"
cat > "$WORK/debian/control" <<'EOF'
Source: hx6zip-peony
Section: utils
Priority: optional
Maintainer: Hx6Zip contributors
Standards-Version: 4.5.0

Package: hx6zip-peony
Architecture: amd64
Description: Peony file manager actions for Hx6Zip
EOF
install -Dm755 "$PLUGIN" "$PKG/usr/lib/x86_64-linux-gnu/peony-extensions/libhx6zip-peony.so"
SHLIBS="$(cd "$WORK" && dpkg-shlibdeps -O -e debian/hx6zip-peony/usr/lib/x86_64-linux-gnu/peony-extensions/libhx6zip-peony.so)"
SHLIBS="${SHLIBS#shlibs:Depends=}"
if [[ -z "$SHLIBS" ]]; then
    printf 'Could not determine shared-library dependencies.\n' >&2
    exit 1
fi

install -Dm644 "$ROOT/LICENSE" "$PKG/usr/share/doc/hx6zip-peony/copyright"
cat > "$PKG/DEBIAN/control" <<EOF
Package: hx6zip-peony
Version: $VERSION
Architecture: amd64
Maintainer: Hx6Zip contributors
Section: utils
Priority: optional
Depends: hx6zip (= $VERSION), peony (>= 3.0), peony (<< 3.1), $QT_ABI, $SHLIBS
Description: Hx6Zip actions for Peony 3.0
 Provides context-menu archive actions for the Peony file manager.
EOF
OUTPUT_DIR="$ROOT/dist/linux"
OUTPUT="$OUTPUT_DIR/hx6zip-peony_${VERSION}_amd64.deb"
mkdir -p "$OUTPUT_DIR"
dpkg-deb --root-owner-group --build "$PKG" "$OUTPUT"
printf 'Created %s\n' "$OUTPUT"
