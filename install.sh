#!/usr/bin/env bash
# steam-prefix-links installer: install, update (just run it again) or uninstall.
# Usage is printed by --help; see README.md for details.
set -euo pipefail

# Everything is inside main(), called on the last line, so a half-downloaded
# script piped into bash never runs partially.

REPO="${STEAM_PREFIX_LINKS_REPO:-https://github.com/wolfedme/steam-prefix-links}"
BIN="$HOME/.local/bin/steam-prefix-links"
UNIT_DIR="$HOME/.config/systemd/user"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
[[ "$APPS_DIR" == /* ]] || APPS_DIR="$HOME/.local/share/applications"
LAUNCHER="$APPS_DIR/steam-prefix-links.desktop"
DEFAULT_OUTPUT="$HOME/Games/Proton Prefixes"
TMP=""

usage() {
    cat <<'EOF'
steam-prefix-links installer

  curl -fsSL https://raw.githubusercontent.com/wolfedme/steam-prefix-links/main/install.sh | bash

Run the same command again to update. Options go after `bash -s --` when piping,
for example: ... | bash -s -- -o ~/Prefixes

  -o, --output DIR   folder for the links (asked on first install, kept on updates)
      --release TAG  install that release (e.g. v1.0.0-rc.1) instead of the latest one
      --from-source  build this checkout with cargo instead of downloading a release
      --uninstall    remove the app, its timer, its config, its menu entry and its links
  -h, --help         show this help
EOF
}

say() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

config_file() {
    local base="${XDG_CONFIG_HOME:-}"
    [[ "$base" == /* ]] || base="$HOME/.config"
    printf '%s/steam-prefix-links/config' "$base"
}

# The `output` folder from the config file, if set (same rules as the binary).
config_output() {
    [[ -f "$1" ]] || return 0
    local v
    v=$(sed -n 's/^[[:space:]]*output[[:space:]]*=[[:space:]]*//p' "$1" | tail -n 1)
    v="${v%"${v##*[![:space:]]}"}"
    [[ "$v" == \"*\" ]] && v="${v:1:${#v}-2}"
    [[ "$v" == "~" ]] && v="$HOME"
    [[ "$v" == \~/* ]] && v="$HOME/${v:2}"
    printf '%s' "$v"
}

expand_path() {
    local p="$1"
    [[ "$p" == "~" ]] && p="$HOME"
    [[ "$p" == \~/* ]] && p="$HOME/${p:2}"
    [[ "$p" == /* ]] || p="$PWD/$p"
    realpath -m -- "$p"
}

# Ask on the terminal even when the script itself arrives through a pipe.
ask() {
    local reply=""
    if { exec 3</dev/tty; } 2>/dev/null; then
        read -r -e -u 3 -p "$1" reply || true
        exec 3<&-
    fi
    printf '%s' "$reply"
}

# Is version $1 newer than $2? Pre-releases sort before their release: 1.0.0-rc.1 < 1.0.0.
version_newer() {
    local a="$1" b="$2" am="${1%%-*}" bm="${2%%-*}"
    [[ "$a" != "$b" ]] || return 1
    if [[ "$am" != "$bm" ]]; then
        [[ "$(printf '%s\n' "$am" "$bm" | sort -V | tail -n 1)" == "$am" ]]
        return
    fi
    [[ "$a" == *-* ]] || return 0
    [[ "$b" == *-* ]] || return 1
    [[ "$(printf '%s\n' "${a#*-}" "${b#*-}" | sort -V | tail -n 1)" == "${a#*-}" ]]
}

installed_version() {
    [[ -x "$BIN" ]] || return 0
    "$BIN" --version 2>/dev/null | awk '{print $2}' || true
}

# Our own links only: symlinks pointing into a steamapps/compatdata folder.
remove_links() {
    [[ -d "$1" ]] || return 0
    find "$1" -mindepth 1 -maxdepth 1 -type l -lname '*/steamapps/compatdata/*' -delete
    rmdir "$1" 2>/dev/null || true
}

# Puts the binary and units into $TMP/pkg and prints the version it is installing.
# Prints nothing when the installed version is already the latest.
fetch_release() {
    local wanted="$1" target tag asset current cmd
    case "$(uname -m)" in
        x86_64) target=x86_64-unknown-linux-musl ;;
        *) die "no prebuilt binary for $(uname -m); clone the repository and run ./install.sh --from-source" ;;
    esac
    for cmd in curl tar sha256sum; do
        command -v "$cmd" >/dev/null || die "$cmd is required"
    done

    if [[ -n "$wanted" ]]; then
        tag="v${wanted#v}"
    else
        tag=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$REPO/releases/latest") \
            || die "couldn't reach $REPO"
        tag="${tag##*/}"
        [[ "$tag" == v* ]] || die "no release published yet at $REPO/releases"
    fi

    current=$(installed_version)
    [[ "v$current" == "$tag" ]] && return 0
    if [[ -z "$wanted" && -n "$current" ]] && version_newer "$current" "${tag#v}"; then
        say "Installed version $current is newer than the latest release $tag; keeping it" >&2
        return 0
    fi

    asset="steam-prefix-links-$target.tar.gz"
    say "Downloading steam-prefix-links $tag" >&2
    curl -fsSL -o "$TMP/$asset" "$REPO/releases/download/$tag/$asset" \
        || die "download failed (is there a release $tag at $REPO/releases?)"
    curl -fsSL -o "$TMP/SHA256SUMS" "$REPO/releases/download/$tag/SHA256SUMS" || die "download failed"
    (cd "$TMP" && grep "  $asset\$" SHA256SUMS | sha256sum -c --quiet -) >/dev/null 2>&1 \
        || die "checksum mismatch for $asset; nothing was installed"
    mkdir "$TMP/pkg"
    tar -xzf "$TMP/$asset" -C "$TMP/pkg" --strip-components=1
    local got
    got=$("$TMP/pkg/steam-prefix-links" --version 2>/dev/null | awk '{print $2}') || true
    [[ "v$got" == "$tag" ]] \
        || die "release $tag contains version ${got:-unknown}, so the release looks broken; nothing was installed. Please report it: $REPO/issues"
    printf '%s' "${tag#v}"
}

build_from_source() {
    local dir src="${BASH_SOURCE[0]:-}"
    [[ -n "$src" && -f "$src" ]] || die "--from-source must be run as ./install.sh from a clone of the repository"
    dir=$(cd "$(dirname "$src")" && pwd)
    grep -q '^name = "steam-prefix-links"' "$dir/Cargo.toml" 2>/dev/null \
        || die "--from-source must be run as ./install.sh from a clone of the repository"
    command -v cargo >/dev/null || die "cargo is required for --from-source (https://rustup.rs)"
    (cd "$dir" && cargo build --release --locked) >&2
    mkdir "$TMP/pkg"
    cp "$dir/target/release/steam-prefix-links" "$dir"/systemd/steam-prefix-links.{service,timer} "$TMP/pkg/"
    "$TMP/pkg/steam-prefix-links" --version | awk '{print $2}'
}

# Quote a path for a .desktop Exec= line (Desktop Entry Specification).
desktop_quote() {
    local p="$1"
    p="${p//\\/\\\\}"
    p="${p//\"/\\\"}"
    p="${p//\$/\\\$}"
    p="${p//\`/\\\`}"
    p="${p//%/%%}"
    printf '"%s"' "$p"
}

# App-menu entry "Proton Prefixes": refreshes the links and opens the folder.
install_launcher() {
    mkdir -p "$APPS_DIR"
    cat > "$LAUNCHER" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Proton Prefixes
GenericName=Steam Proton prefixes
Comment=Open your Steam games' Proton prefixes by name
Exec=$(desktop_quote "$BIN") open
Icon=folder-games
Terminal=false
Categories=Game;Utility;
Keywords=steam;proton;wine;prefix;compatdata;
DESKTOP
}

uninstall() {
    local cfg output
    cfg=$(config_file)
    output=$(config_output "$cfg")
    output="${output:-$DEFAULT_OUTPUT}"
    systemctl --user disable --now steam-prefix-links.timer 2>/dev/null || true
    rm -f "$BIN" "$UNIT_DIR/steam-prefix-links.service" "$UNIT_DIR/steam-prefix-links.timer" "$LAUNCHER"
    rm -rf "$UNIT_DIR/steam-prefix-links.service.d"
    systemctl --user daemon-reload 2>/dev/null || true
    rm -f "$cfg"
    rmdir "$(dirname "$cfg")" 2>/dev/null || true
    remove_links "$output"
    if [[ -d "$output" ]]; then say "Kept $output (it contains other files)"; fi
    say "steam-prefix-links removed. Your Proton prefixes were not touched."
}

main() {
    local opt_output="" opt_release="" from_source=0
    while [[ $# -gt 0 ]]; do
        case "$1" in
            -o|--output) [[ $# -ge 2 ]] || die "$1 needs a folder"; opt_output="$2"; shift 2 ;;
            --release) [[ $# -ge 2 ]] || die "$1 needs a tag like v1.0.0"; opt_release="$2"; shift 2 ;;
            --from-source) from_source=1; shift ;;
            --uninstall) uninstall; return ;;
            -h|--help) usage; return ;;
            *) usage >&2; die "unknown argument: $1" ;;
        esac
    done

    # Pick the folder first, so a bad choice fails before anything is downloaded.
    local cfg previous output answer
    cfg=$(config_file)
    previous=$(config_output "$cfg")
    if [[ -n "$opt_output" ]]; then
        output=$(expand_path "$opt_output")
    elif [[ -n "$previous" ]]; then
        output="$previous"
    else
        answer=$(ask "Folder for the links [${DEFAULT_OUTPUT/#$HOME/\~}]: ")
        output=$(expand_path "${answer:-$DEFAULT_OUTPUT}")
    fi
    [[ "$output" != *$'\n'* ]] || die "folder names with line breaks aren't supported"
    [[ ! -e "$output" || -d "$output" ]] || die "$output exists and is not a folder"

    TMP=$(mktemp -d)
    trap 'rm -rf "$TMP"' EXIT
    local before new
    before=$(installed_version)
    if (( from_source )); then
        new=$(build_from_source)
    else
        new=$(fetch_release "$opt_release")
    fi

    if [[ -n "$new" ]]; then
        install -Dm755 "$TMP/pkg/steam-prefix-links" "$BIN"
        install -Dm644 "$TMP/pkg/steam-prefix-links.service" "$UNIT_DIR/steam-prefix-links.service"
        install -Dm644 "$TMP/pkg/steam-prefix-links.timer" "$UNIT_DIR/steam-prefix-links.timer"
        if [[ -z "$before" ]]; then
            say "Installed $new"
        elif [[ "$before" == "$new" ]]; then
            say "Reinstalled $new"
        elif version_newer "$new" "$before"; then
            say "Updated $before -> $new"
        else
            say "Installed $new (was $before)"
        fi
    elif [[ -n "$before" ]]; then
        say "steam-prefix-links $before is up to date"
    fi

    if [[ "$output" != "$previous" ]]; then
        mkdir -p "$(dirname "$cfg")"
        printf '# Written by install.sh. Re-run it with -o DIR, or edit this file, to change the folder.\noutput = "%s"\n' \
            "$output" > "$cfg"
        if [[ -n "$previous" && -d "$previous" ]]; then
            remove_links "$previous"
            say "Moved links from $previous to $output"
        fi
    fi

    install_launcher

    if systemctl --user daemon-reload 2>/dev/null; then
        systemctl --user enable --now steam-prefix-links.timer >/dev/null 2>&1 \
            || say "warning: couldn't enable the timer; run: systemctl --user enable --now steam-prefix-links.timer"
    else
        say "warning: no systemd user session found; links won't refresh automatically"
    fi

    "$BIN"
    case ":$PATH:" in
        *":$HOME/.local/bin:"*) ;;
        *) say "Note: ~/.local/bin isn't in your PATH; run it as $BIN" ;;
    esac
}

main "$@"
