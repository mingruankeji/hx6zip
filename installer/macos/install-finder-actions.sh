#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "Finder actions can only be installed on macOS." >&2
    exit 1
fi

script_dir="$(cd "$(dirname "$0")" && pwd -P)"
app="${1:-$script_dir/../../dist/macos/Hx6Zip.app}"
mode="${2:-install}"
if [[ "$mode" != install && "$mode" != --uninstall ]]; then
    echo "Unknown Finder action operation: $mode" >&2
    exit 1
fi
if [[ "$mode" == install && ! -x "$app/Contents/MacOS/hx6zip" ]]; then
    echo "Hx6Zip.app not found: $app" >&2
    exit 1
fi
if [[ -d "$app" ]]; then
    app="$(cd "$app" && pwd -P)"
elif [[ "$app" != /* ]]; then
    echo "An absolute application path is required: $app" >&2
    exit 1
fi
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

shell_quote() {
    printf "'"
    printf '%s' "$1" | sed "s/'/'\\\\''/g"
    printf "'"
}

work="$(mktemp -d "${TMPDIR:-/tmp}/hx6zip-finder-actions.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT

for item in "${actions[@]}"; do
    name="${item%%|*}"
    flag="${item#*|}"
    destination="$services/Hx6Zip - $name.workflow"
    workflow="$work/Hx6Zip - $name.workflow/Contents"
    mkdir -p "$workflow"
    cp "$script_dir/finder-workflow.plist" "$workflow/document.wflow"
    cp "$script_dir/finder-service.plist" "$workflow/Info.plist"
    cp "$script_dir/finder-action.sh" "$workflow/action.sh"
    mkdir -p "$workflow/Resources/zh-Hans.lproj" "$workflow/Resources/zh_CN.lproj" "$workflow/Resources/en.lproj"
    cp "$script_dir/ServicesMenu.strings" "$workflow/Resources/zh-Hans.lproj/ServicesMenu.strings"
    cp "$script_dir/ServicesMenu.strings" "$workflow/Resources/zh_CN.lproj/ServicesMenu.strings"
    cp "$script_dir/ServicesMenu.en.strings" "$workflow/Resources/en.lproj/ServicesMenu.strings"
    command="exec /bin/bash $(shell_quote "$destination/Contents/action.sh") $(shell_quote "$app") $(shell_quote "$flag") \"\$@\""
    plutil -replace actions.0.action.ActionParameters.COMMAND_STRING -string "$command" "$workflow/document.wflow"
    plutil -replace NSServices.0.NSMenuItem.default -string "Hx6Zip - $name" "$workflow/Info.plist"
done

for item in "${actions[@]}"; do
    name="${item%%|*}"
    destination="$services/Hx6Zip - $name.workflow"
    if [[ -e "$destination" || -L "$destination" ]]; then
        if [[ -L "$destination" || ! -d "$destination" ]] ||
            ! diff -qr "$destination" "$work/Hx6Zip - $name.workflow" >/dev/null; then
            echo "Refusing to alter existing workflow: $destination" >&2
            exit 1
        fi
    fi
done

if [[ "$mode" == --uninstall ]]; then
    for item in "${actions[@]}"; do
        name="${item%%|*}"
        destination="$services/Hx6Zip - $name.workflow"
        if [[ -d "$destination" && ! -L "$destination" ]]; then
            rm -r "$destination"
        fi
    done
else
    mkdir -p "$services"
    for item in "${actions[@]}"; do
        name="${item%%|*}"
        destination="$services/Hx6Zip - $name.workflow"
        if [[ ! -e "$destination" && ! -L "$destination" ]]; then
            mkdir "$destination"
            if ! mv "$work/Hx6Zip - $name.workflow/Contents" "$destination/Contents"; then
                rmdir "$destination"
                echo "Unable to install workflow: $destination" >&2
                exit 1
            fi
        fi
    done
fi

/System/Library/CoreServices/pbs -update
echo "Processed Hx6Zip Finder quick actions ($mode) for $app"
