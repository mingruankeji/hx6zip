#!/bin/bash

resolve_console_user() {
    console_user="$(/usr/bin/stat -f '%Su' /dev/console)"
    if [[ -z "$console_user" || "$console_user" == root || "$console_user" == loginwindow ]]; then
        echo "Cannot manage Finder actions without a logged-in console user." >&2
        return 1
    fi
    uid="$(/usr/bin/id -u "$console_user")"
    if [[ "$uid" == 0 ]]; then
        echo "Cannot manage Finder actions for root." >&2
        return 1
    fi
    home="$(/usr/bin/dscl /Search -read "/Users/$console_user" NFSHomeDirectory | /usr/bin/sed -n 's/^NFSHomeDirectory: //p')"
    if [[ "$home" != /* || ! -d "$home" ]]; then
        echo "Cannot find the console user's home directory." >&2
        return 1
    fi
}

run_as_console_user() {
    /bin/launchctl asuser "$uid" /usr/bin/sudo -A -u "$console_user" \
        /usr/bin/env HOME="$home" /bin/bash "$@"
}
