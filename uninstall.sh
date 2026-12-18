#!/usr/bin/env bash
# Removes steam-prefix-links, its config and its links. Your Proton prefixes are never touched.
set -euo pipefail

CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/steam-prefix-links/config"
[[ "${XDG_CONFIG_HOME:-}" == /* ]] || CONFIG="$HOME/.config/steam-prefix-links/config"

output="$HOME/Games/Proton Prefixes"
if [[ -f "$CONFIG" ]]; then
    v=$(sed -n 's/^[[:space:]]*output[[:space:]]*=[[:space:]]*//p' "$CONFIG" | tail -n 1)
    v="${v%"${v##*[![:space:]]}"}"
    [[ "$v" == \"*\" ]] && v="${v:1:${#v}-2}"
    [[ "$v" == "~" ]] && v="$HOME"
    [[ "$v" == \~/* ]] && v="$HOME/${v:2}"
    [[ -n "$v" ]] && output="$v"
fi

systemctl --user disable --now steam-prefix-links.timer 2>/dev/null || true
rm -f "$HOME/.local/bin/steam-prefix-links" \
      "$HOME/.config/systemd/user/steam-prefix-links.service" \
      "$HOME/.config/systemd/user/steam-prefix-links.timer"
rm -rf "$HOME/.config/systemd/user/steam-prefix-links.service.d"
rm -f "$CONFIG"
rmdir "$(dirname "$CONFIG")" 2>/dev/null || true
systemctl --user daemon-reload 2>/dev/null || true

# Only our own links (symlinks into steamapps/compatdata); the folder goes only if it's then empty.
if [[ -d "$output" ]]; then
    find "$output" -mindepth 1 -maxdepth 1 -type l -lname '*/steamapps/compatdata/*' -delete
    rmdir "$output" 2>/dev/null || echo "Kept $output (it contains other files)"
fi
echo "steam-prefix-links removed."
