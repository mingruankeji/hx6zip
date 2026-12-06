#!/bin/bash
set -euo pipefail

if [[ "${3:-}" != "/" ]]; then
    echo "Run the uninstaller on the startup volume." >&2
    exit 1
fi
app="/Applications/Hx6Zip.app"
script_dir="$(cd "$(dirname "$0")" && pwd -P)"
source "$script_dir/pkg-console-user.sh"
resolve_console_user

if [[ -L "$app" || ( -e "$app" && ! -d "$app" ) ]]; then
    echo "Refusing to remove an unexpected application path: $app" >&2
    exit 1
fi
if [[ -d "$app" ]]; then
    identifier="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")"
    if [[ "$identifier" != com.mingruankeji.hx6zip ]]; then
        echo "Refusing to remove an application with a different identifier: $app" >&2
        exit 1
    fi
    /usr/bin/codesign --verify --deep --strict "$app"
    processes="$(/bin/ps -axo command=)"
    if /usr/bin/grep -Eq '^/Applications/Hx6Zip\.app/Contents/MacOS/hx6zip([[:space:]]|$)' <<< "$processes"; then
        echo "Quit Hx6Zip before uninstalling." >&2
        exit 1
    fi
fi

run_as_console_user "$script_dir/FinderActions/install-finder-actions.sh" "$app" --uninstall
if [[ -d "$app" ]]; then
    rm -rf "$app"
fi
receipts="$(/usr/sbin/pkgutil --pkgs)"
if /usr/bin/grep -Fxq 'com.mingruankeji.hx6zip.pkg' <<< "$receipts"; then
    /usr/sbin/pkgutil --forget com.mingruankeji.hx6zip.pkg
fi
echo "Hx6Zip and the console user's unmodified Finder actions were removed. User settings were preserved."
