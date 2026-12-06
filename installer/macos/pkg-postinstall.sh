#!/bin/bash
set -euo pipefail

if [[ "${3:-}" != "/" ]]; then
    echo "Install Hx6Zip on the startup volume to set up Finder actions." >&2
    exit 1
fi
app="/Applications/Hx6Zip.app"
script_dir="$(cd "$(dirname "$0")" && pwd -P)"
source "$script_dir/pkg-console-user.sh"
resolve_console_user
run_as_console_user "$app/Contents/Resources/FinderActions/install-finder-actions.sh" "$app"
