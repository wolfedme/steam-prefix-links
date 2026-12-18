#!/usr/bin/env bash
# Builds steam-prefix-links, installs it for the current user and enables the timer.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --locked
install -Dm755 target/release/steam-prefix-links "$HOME/.local/bin/steam-prefix-links"
install -Dm644 systemd/steam-prefix-links.service "$HOME/.config/systemd/user/steam-prefix-links.service"
install -Dm644 systemd/steam-prefix-links.timer   "$HOME/.config/systemd/user/steam-prefix-links.timer"
systemctl --user daemon-reload
systemctl --user enable --now steam-prefix-links.timer
"$HOME/.local/bin/steam-prefix-links"
