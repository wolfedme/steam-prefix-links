# steam-prefix-links

[![CI](https://github.com/wolfedme/steam-prefix-links/actions/workflows/ci.yml/badge.svg)](https://github.com/wolfedme/steam-prefix-links/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Readable names for Steam's Proton prefixes.**

Steam stores every game's Wine prefix under a bare number, like `steamapps/compatdata/1245620`.
When you need to drop in a mod, edit a config or check a save file, you end up looking up app IDs.

`steam-prefix-links` keeps a folder of named links that point straight at them:

```
~/Games/Proton Prefixes/
├── Baldur's Gate 3 (1086940)          -> ~/.local/share/Steam/steamapps/compatdata/1086940
├── DARK SOULS™: REMASTERED (570940)   -> /mnt/games/SteamLibrary/steamapps/compatdata/570940
├── ELDEN RING (1245620)               -> ~/.local/share/Steam/steamapps/compatdata/1245620
├── Heroic (3123456789)                -> …/compatdata/3123456789    ← non-Steam shortcut
└── Unknown (1091500)                  -> …/compatdata/1091500       ← game no longer installed
```

Pin that folder in your file manager (in Dolphin, drag it into **Places**) and every prefix is
one click away. It works just as well in a terminal:

```sh
cd ~/Games/Proton\ Prefixes/ELDEN*/pfx/drive_c
```

## Features

- **All your libraries:** reads `libraryfolders.vdf`, so games on other drives are included.
- **Non-Steam games:** shortcuts you added to Steam are named from `shortcuts.vdf`.
- **Native and Flatpak Steam:** both are detected automatically.
- **Safe by design:** it never writes to Steam's folders. In its own folder it only ever removes
  symlinks, so your own files there are left alone.
- **Tiny:** a single ~400 KB binary with no dependencies beyond the system C library.
- **Hands-off:** a systemd user timer refreshes the links one minute after login and then once a day.
- **Offline:** makes no network requests and sends no data anywhere.

## Install

Requirements: Linux with systemd, plus a Rust toolchain to build it
(`sudo pacman -S rust` on Arch/CachyOS, or [rustup](https://rustup.rs) anywhere).

```sh
git clone https://github.com/wolfedme/steam-prefix-links
cd steam-prefix-links
./install.sh
```

The script asks where the links should go. Press Enter to keep the default,
`~/Games/Proton Prefixes`. To choose the folder without the question, for example in a script:

```sh
./install.sh -o ~/Prefixes
```

`install.sh` builds the release binary and copies it to `~/.local/bin/`. It saves your folder
choice, installs the systemd user units to `~/.config/systemd/user/`, enables the timer and runs
the tool once. Nothing is installed system-wide and no root access is needed.

To **change the folder** later, run `./install.sh` again and enter a new one, or use
`./install.sh -o NEW_DIR`. The links move with it. Only the tool's own links are removed from the
old folder, and the folder itself is deleted only if it's then empty.

## Usage

The timer keeps things up to date, but you can run the tool by hand at any time. This is handy right
after a new game's first launch, which is when Steam creates its prefix:

```sh
steam-prefix-links
```

```
Usage: steam-prefix-links [-o DIR] [--steam-root DIR]

  -o, --output DIR      folder for the links (default: from the config file,
                        otherwise ~/Games/Proton Prefixes)
      --steam-root DIR  Steam directory (default: auto-detect)
  -h, --help            show help
  -V, --version         show version
```

### Config file

The folder you pick during install is stored in `~/.config/steam-prefix-links/config`
(or under `$XDG_CONFIG_HOME` if you've set it). Both the timer and manual runs read it:

```ini
# lines starting with # are comments
output = "~/Games/Proton Prefixes"
```

You can also edit it by hand; it takes effect on the next run. If you do, delete the old links
folder yourself, since only `install.sh` cleans up the old folder when the setting changes.
A folder passed with `-o` takes precedence over the config file.

## How it works

| Prefix                     | Where the name comes from                          |
|----------------------------|----------------------------------------------------|
| Steam game                 | `steamapps/appmanifest_<id>.acf` in any library    |
| Non-Steam shortcut         | `userdata/*/config/shortcuts.vdf`                  |
| Uninstalled / unknown game | shown as `Unknown (<id>)`                          |

On each run the tool:

1. finds Steam (`~/.local/share/Steam`, `~/.steam/steam` or the Flatpak location),
2. reads every reachable library from `libraryfolders.vdf`,
3. collects game names from app manifests and non-Steam shortcuts,
4. makes the output folder match: it adds new links, fixes links that point to the wrong place,
   and removes links whose prefix is gone.

If a library's drive isn't mounted, its links are removed and come back on the next run after
it's mounted again.

## FAQ

**Does it change anything in my prefixes or in Steam?**
No. It only reads Steam's files. The links are ordinary symlinks in a folder of their own.

**Does it work with Lutris, Heroic or Bottles prefixes?**
Only for games launched through Steam, including non-Steam shortcuts that run with Proton.
Prefixes that those launchers manage themselves aren't in Steam's `compatdata` folder.

**Does it work on the Steam Deck?**
It should, in desktop mode with Rust installed through rustup, but that hasn't been tested yet.
Reports are welcome.

**Why symlinks and not a file manager plugin?**
Symlinks work in every file manager and terminal, and nothing breaks when your desktop updates.

## Uninstall

```sh
./uninstall.sh
```

This removes the binary, the timer, the config file and the links. The links folder is
deleted only if nothing else is in it. Your Proton prefixes are never touched.

## Development

```sh
cargo test        # unit and integration tests, using a fake Steam folder
cargo clippy --all-targets -- -D warnings
```

## License

[MIT](LICENSE)
