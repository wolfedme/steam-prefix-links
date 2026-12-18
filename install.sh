#!/usr/bin/env bash
# Builds steam-prefix-links, installs it for the current user and enables the timer.
#
#   ./install.sh                  asks for the links folder (Enter keeps the current/default one)
#   ./install.sh -o ~/Prefixes    uses that folder without asking
set -euo pipefail

DEFAULT_OUTPUT="$HOME/Games/Proton Prefixes"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/steam-prefix-links/config"
[[ "${XDG_CONFIG_HOME:-}" == /* ]] || CONFIG="$HOME/.config/steam-prefix-links/config"

usage() { sed -n '2,6s/^# \{0,1\}//p' "$0"; }

# Prints the `output` folder from the config file, if set (same rules as the binary).
config_output() {
    [[ -f "$CONFIG" ]] || return 0
    local v
    v=$(sed -n 's/^[[:space:]]*output[[:space:]]*=[[:space:]]*//p' "$CONFIG" | tail -n 1)
    v="${v%"${v##*[![:space:]]}"}"                 # trim trailing whitespace
    [[ "$v" == \"*\" ]] && v="${v:1:${#v}-2}"      # strip surrounding quotes
    [[ "$v" == "~" ]] && v="$HOME"
    [[ "$v" == \~/* ]] && v="$HOME/${v:2}"
    printf '%s' "$v"
}

output=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        -o|--output) [[ $# -ge 2 ]] || { echo "$1 needs a folder" >&2; exit 2; }; output="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
    esac
done

previous=$(config_output)
if [[ -z "$output" ]]; then
    suggested="${previous:-$DEFAULT_OUTPUT}"
    if [[ -t 0 ]]; then
        read -r -e -p "Folder for the links [${suggested/#$HOME/\~}]: " output || true
    fi
    output="${output:-$suggested}"
fi

# Expand ~ and make the path absolute (relative to where you ran the script).
[[ "$output" == "~" ]] && output="$HOME"
[[ "$output" == \~/* ]] && output="$HOME/${output:2}"
[[ "$output" == /* ]] || output="$PWD/$output"
output=$(realpath -m -- "$output")
if [[ "$output" == *$'\n'* ]]; then echo "folder names with line breaks aren't supported" >&2; exit 2; fi
if [[ -e "$output" && ! -d "$output" ]]; then echo "$output exists and is not a folder" >&2; exit 1; fi

cd "$(dirname "$0")"
cargo build --release --locked

install -Dm755 target/release/steam-prefix-links "$HOME/.local/bin/steam-prefix-links"
install -Dm644 systemd/steam-prefix-links.service "$HOME/.config/systemd/user/steam-prefix-links.service"
install -Dm644 systemd/steam-prefix-links.timer   "$HOME/.config/systemd/user/steam-prefix-links.timer"

mkdir -p "$(dirname "$CONFIG")"
printf '# Written by install.sh. Re-run it or edit this file to change the folder.\noutput = "%s"\n' \
    "$output" > "$CONFIG"

# Moving to a new folder: remove only our own links from the old one, and the folder if it's then empty.
if [[ -n "$previous" && "$previous" != "$output" && -d "$previous" ]]; then
    find "$previous" -mindepth 1 -maxdepth 1 -type l -lname '*/steamapps/compatdata/*' -delete
    rmdir "$previous" 2>/dev/null || true
    echo "Moved links from $previous to $output"
fi

systemctl --user daemon-reload
systemctl --user enable --now steam-prefix-links.timer
"$HOME/.local/bin/steam-prefix-links"
