#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "Finder actions can only be installed on macOS." >&2
    exit 1
fi

script_dir="$(cd "$(dirname "$0")" && pwd -P)"
app="${1:-$script_dir/../../dist/macos/Hx6Zip.app}"
if [[ ! -x "$app/Contents/MacOS/hx6zip" ]]; then
    echo "Hx6Zip.app not found: $app" >&2
    exit 1
fi
app="$(cd "$app" && pwd -P)"
services="$HOME/Library/Services"
actions=(
    "Compress to ZIP|--create-zip"
    "Compress to 7z|--create-7z"
    "Compress each to ZIP|--create-each-zip"
    "Add to archive|--add-to-archive"
    "Extract here|--extract-here"
    "Extract to folder|--extract-folder"
    "Choose extraction folder|--extract-to"
    "Split file|--split-file"
    "Merge files|--merge-files"
)

for item in "${actions[@]}"; do
    name="${item%%|*}"
    if [[ -e "$services/Hx6Zip - $name.workflow" || -L "$services/Hx6Zip - $name.workflow" ]]; then
        echo "Refusing to overwrite existing workflow: $services/Hx6Zip - $name.workflow" >&2
        exit 1
    fi
done

shell_quote() {
    local value="$1"
    value="${value//\'/\'\\\'\'}"
    printf "'%s'" "$value"
}

for item in "${actions[@]}"; do
    name="${item%%|*}"
    flag="${item#*|}"
    workflow="$services/Hx6Zip - $name.workflow/Contents"
    mkdir -p "$workflow"
    cp "$script_dir/finder-workflow.plist" "$workflow/document.wflow"
    cp "$script_dir/finder-service.plist" "$workflow/Info.plist"
    cp "$script_dir/finder-action.sh" "$workflow/action.sh"
    command="exec /bin/bash $(shell_quote "$workflow/action.sh") $(shell_quote "$app") $(shell_quote "$flag") \"\$@\""
    plutil -replace actions.0.action.ActionParameters.COMMAND_STRING -string "$command" "$workflow/document.wflow"
    plutil -replace NSServices.0.NSMenuItem.default -string "Hx6Zip - $name" "$workflow/Info.plist"
done

/System/Library/CoreServices/pbs -update
echo "Installed Hx6Zip Finder quick actions for $app"
