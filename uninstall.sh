#!/usr/bin/env bash
# Removes steam-prefix-links. Your Proton prefixes are never touched.
set -euo pipefail
systemctl --user disable --now steam-prefix-links.timer 2>/dev/null || true
rm -f "$HOME/.local/bin/steam-prefix-links" \
      "$HOME/.config/systemd/user/steam-prefix-links.service" \
      "$HOME/.config/systemd/user/steam-prefix-links.timer"
systemctl --user daemon-reload
echo "Removed. Delete the links folder yourself if you like: ~/Games/Proton Prefixes"
