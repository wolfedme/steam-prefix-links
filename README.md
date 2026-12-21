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
- **Native, Flatpak and Snap Steam:** all detected automatically.
- **Safe by design:** it never writes to Steam's folders. In its own folder it only ever removes
  symlinks, so your own files there are left alone.
- **Tiny:** a single static binary with no dependencies, installed and updated with one command.
- **Hands-off:** a systemd user timer refreshes the links one minute after login and then once a day.
- **Drives that mount late:** links into a library whose drive isn't mounted yet are kept, not deleted.
- **In your app menu:** a "Proton Prefixes" entry refreshes the links and opens the folder.
- **Scriptable:** `list` and `path` commands for the terminal, for example `cd (steam-prefix-links path elden)`.
- **Offline:** the tool itself makes no network requests and sends no data anywhere.
  Only the installer connects to GitHub, to download releases.

## Install

Paste this into a terminal (it works in bash, zsh and fish):

```sh
curl -fsSL https://raw.githubusercontent.com/wolfedme/steam-prefix-links/main/install.sh | bash
```

The first time, it asks where the links should go. Press Enter for the default,
`~/Games/Proton Prefixes`. To pick the folder without the question:

```sh
curl -fsSL https://raw.githubusercontent.com/wolfedme/steam-prefix-links/main/install.sh | bash -s -- -o ~/Prefixes
```

The installer:

- downloads the latest [release](https://github.com/wolfedme/steam-prefix-links/releases)
  (a static binary for x86_64 Linux) and verifies its SHA-256 checksum,
- installs it to `~/.local/bin/` and the systemd user units to `~/.config/systemd/user/`,
- saves your folder choice, enables the timer, adds a **Proton Prefixes** entry to your app menu
  and runs the tool once.

Nothing is installed system-wide, no root access is needed, and you don't need Rust.
If you'd rather read the script before running it, it's [install.sh](install.sh).

### Update

Run the same command again. It installs the latest release if there's a newer one,
otherwise it says you're up to date. Your folder choice is kept, so updates ask no questions.

To try a pre-release, or go back to an older version, name it with `--release`:

```sh
curl -fsSL https://raw.githubusercontent.com/wolfedme/steam-prefix-links/main/install.sh | bash -s -- --release v1.0.0-rc.1
```

A plain re-run later moves you to the newest regular release again once it's out.

### Change the folder

Run the install command with `-o NEW_DIR`. The links move with it: only the tool's own links are
removed from the old folder, and that folder is deleted only if it's then empty.

### Uninstall

```sh
curl -fsSL https://raw.githubusercontent.com/wolfedme/steam-prefix-links/main/install.sh | bash -s -- --uninstall
```

This removes the binary, the timer, the config file, the app-menu entry and the links. The links folder is deleted only
if nothing else is in it. Your Proton prefixes are never touched.

### Build from source

You need a [Rust](https://rustup.rs) toolchain (`sudo pacman -S rust` on Arch/CachyOS). This is also
the way to go on CPUs other than x86_64:

```sh
git clone https://github.com/wolfedme/steam-prefix-links
cd steam-prefix-links
./install.sh --from-source
```

## Usage

The timer keeps the links up to date. Steam creates a prefix the first time you launch a game,
so if you want a brand-new game's link right away, run the tool by hand, or open
**Proton Prefixes** from your app menu (that refreshes the links too):

```sh
steam-prefix-links             # same as: steam-prefix-links sync
```

Find a prefix from the terminal by part of its name, or by its app ID:

```sh
steam-prefix-links path elden          # prints the path of ELDEN RING's prefix
cd (steam-prefix-links path elden)     # fish
cd "$(steam-prefix-links path elden)"  # bash/zsh
steam-prefix-links open elden          # opens it in your file manager
```

If a search matches several games, the tool lists them so you can be more specific.
An exact name or app ID always wins, so `path "elden ring"` picks ELDEN RING, not ELDEN RING NIGHTREIGN.

`list` prints every prefix as name, app ID and path, separated by tabs, sorted by name. It's handy
with other tools, for example `steam-prefix-links list | fzf`.

```
Usage: steam-prefix-links [OPTIONS] [COMMAND]

Commands:
  sync           update the links folder (the default)
  list           print every prefix as: name <TAB> app ID <TAB> path
  path QUERY     print the path of the prefix whose name contains QUERY (or whose app ID is QUERY)
  open [QUERY]   update the links, then open the links folder (or a matching prefix)
                 in your file manager

Options:
  -o, --output DIR      folder for the links
                        (default: `output` in ~/.config/steam-prefix-links/config,
                         otherwise ~/Games/Proton Prefixes)
      --steam-root DIR  Steam directory (default: auto-detect)
  -h, --help            show this help
  -V, --version         show version
```

### Config file

The folder you pick during install is stored in `~/.config/steam-prefix-links/config`
(or under `$XDG_CONFIG_HOME` if you've set it). Every command reads it:

```ini
# lines starting with # are comments
output = "~/Games/Proton Prefixes"
```

You can also edit it by hand; it takes effect on the next run. If you do, delete the old links
folder yourself, since only the installer cleans up the old folder when the setting changes.
A folder passed with `-o` takes precedence over the config file.

## How it works

| Prefix                     | Where the name comes from                          |
|----------------------------|----------------------------------------------------|
| Steam game                 | `steamapps/appmanifest_<id>.acf` in any library    |
| Non-Steam shortcut         | `userdata/*/config/shortcuts.vdf`                  |
| Uninstalled / unknown game | shown as `Unknown (<id>)`                          |

On each run the tool:

1. finds Steam (`~/.local/share/Steam`, `~/.steam/steam`, or the Flatpak or Snap location),
2. reads every reachable library from `libraryfolders.vdf`,
3. collects game names from app manifests and non-Steam shortcuts,
4. makes the output folder match: it adds new links, fixes links that point to the wrong place,
   and removes links whose prefix is gone.

If a library's drive isn't mounted when the tool runs, its links are kept as they are. They point
nowhere until the drive is mounted again. Links are only removed when their prefix is really gone,
or when Steam no longer lists the library at all.

## FAQ

**Does it change anything in my prefixes or in Steam?**
No. It only reads Steam's files. The links are ordinary symlinks in a folder of their own.

**Does it work with Lutris, Heroic or Bottles prefixes?**
Only for games launched through Steam, including non-Steam shortcuts that run with Proton.
Prefixes that those launchers manage themselves aren't in Steam's `compatdata` folder.

**Does it work on the Steam Deck?**
It should, using the install command in desktop mode, but that hasn't been tested yet.
Reports are welcome.

**Why symlinks and not a file manager plugin?**
Symlinks work in every file manager and terminal, and nothing breaks when your desktop updates.

## Development

```sh
cargo test                     # unit and integration tests, using a fake Steam folder
cargo clippy --all-targets -- -D warnings
shellcheck install.sh
./install.sh --from-source     # install your local build
```

### Releasing

1. Set `version` in `Cargo.toml` (for example `1.0.0`, or `1.0.0-rc.1` for a pre-release) and run
   `cargo build` so `Cargo.lock` updates. Commit both and merge to `main`.
2. Create the tag, either way works:
   - push it with git: `git tag v1.0.0 && git push origin v1.0.0`, or
   - on GitHub, **Releases → Draft a new release**, type the new tag (for example `v1.0.0`),
     write release notes if you like, and publish.

The [release workflow](.github/workflows/release.yml) then checks that the tag matches `Cargo.toml`
and runs the tests. It builds a static x86_64 binary and attaches it to the release, together with a
`SHA256SUMS` file. This takes about two minutes. If you made the release on GitHub, it uses your
release; otherwise it creates one with notes generated from the merged pull requests.
Until the files are attached, the install command reports that the download failed.

Tags with a hyphen, like `v1.0.0-rc.1`, become **pre-releases**, even if you forget to tick
"Set as a pre-release" on GitHub. The install command ignores them unless someone asks for one
with `--release`, so they're safe for testing.

To turn a release candidate into the final release, set the version to `1.0.0`, merge, and create a
new `v1.0.0` tag. Don't rename the rc release on GitHub instead: its files were built as the rc, and
the installer refuses a release whose binary reports a different version.

To rebuild the files for an existing tag, go to **Actions → Release → Run workflow** and enter the tag.

## License

[MIT](LICENSE)
