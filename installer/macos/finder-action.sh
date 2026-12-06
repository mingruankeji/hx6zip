#!/bin/bash
set -euo pipefail

app="$1"
action="$2"
shift 2

fail() {
    /usr/bin/osascript -e "display alert \"Hx6Zip\" message \"$1\" as warning" >&2
    exit 1
}

[[ -x "$app/Contents/MacOS/hx6zip" ]] || fail "Hx6Zip.app was moved or removed. Reinstall the Finder actions."
[[ $# -gt 0 ]] || fail "Select at least one file or folder."

case "$action" in
    --extract-here|--extract-folder|--extract-to|--split-file)
        [[ $# -eq 1 && -f "$1" ]] || fail "Select exactly one file for this action."
        ;;
    --create-zip|--create-7z|--create-each-zip|--add-to-archive|--merge-files)
        ;;
    *)
        fail "Unknown Finder action."
        ;;
esac

if ! /usr/bin/open -n -a "$app" --args "$action" "$@"; then
    fail "Could not start Hx6Zip."
fi
