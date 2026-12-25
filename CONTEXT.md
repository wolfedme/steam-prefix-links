# CONTEXT.md

Background for anyone, human or agent, picking up this project: why it exists, what was decided
and why, what went wrong once, and what's planned. Working rules are in [AGENTS.md](AGENTS.md).

## Why it exists

Steam names each game's Proton prefix by its app ID (`steamapps/compatdata/1245620`). To mod a
game, edit a config or rescue a save, you have to look up which number is which game. The original
idea was a Dolphin extension that shows the game name next to the number.

The maintainer is Max (GitHub `wolfedme`; personal brand "wulf0x"). He runs CachyOS with
KDE Plasma (Wayland) and a Steam Deck. His brief was: **"the most simple, unobtrusive way that
can possibly cause the most minimal issues, while being convenient."** That sentence decides most
trade-offs here.

## Key decisions

| Decision | Why | Rejected alternatives |
|---|---|---|
| A folder of symlinks named `Name (appid)` | Works in every file manager and terminal; nothing breaks when the desktop updates | **Dolphin plugin:** its plugin types can't rename or label items. **KIO worker** (a `compatdata:/` location): compiled against KDE libraries, breaks on rolling-release updates |
| Rust, a single static musl binary | No interpreter needed, nothing to break, easy to ship | Python: the first prototype, replaced because the maintainer wanted something more efficient and dependency-free |
| No crates | Keeps the binary static and the build trivial | clap, serde, a VDF crate |
| Systemd user timer: 1 min after login, then daily | The maintainer found a 10-minute interval "runs too often" | A `.path` unit watching `compatdata` (possible later, see roadmap) |
| Folder choice stored in a config file | The timer and manual runs then use the same folder | A systemd drop-in with `-o`: manual runs would still use the default folder |
| `curl \| bash` installer that also updates and uninstalls | One command for everything; re-running it updates | Separate uninstall script (merged into `--uninstall`) |
| The installer asks for the folder only on first install | Updates ask no questions | Asking every time |
| Links into unmounted libraries are kept | With a daily timer, a drive that mounts late would otherwise lose its links for a day | Removing them |
| App-menu entry "Proton Prefixes" (runs `open`) | Makes it feel like an app without being one | A real GUI (needs Qt/GTK, can't be static, breaks on updates); a Dolphin right-click menu (can't be limited to one folder, would show on every folder) |
| A real GUI or terminal UI postponed | Dolphin plus the folder already covers browse, search and open | A terminal UI (ratatui) is the best fit if it's ever wanted, since it stays static; a Qt app only as a separate optional companion |

## How names are found

- Steam games: `steamapps/appmanifest_<id>.acf` in every library from `libraryfolders.vdf`.
- Non-Steam shortcuts: binary `userdata/*/config/shortcuts.vdf`. The `appid` field is a signed
  32-bit int; prefixes use it as unsigned.
- Anything else shows as `Unknown (<id>)`, typically games that were uninstalled.
- Steam is searched at `~/.local/share/Steam`, `~/.steam/steam`, `~/.steam/root`, Flatpak
  (`~/.var/app/com.valvesoftware.Steam/...`) and Snap (`~/snap/steam/common/...`).
- If one app ID has prefixes in several libraries, the library where the game is installed wins.

## History

- **Python prototype**, then a **Rust rewrite**, then the public repo `wolfedme/steam-prefix-links` (MIT).
- **PR #1:** the installer lets you choose the links folder; added the config file.
- **PR #2:** `curl | bash` install and update from GitHub releases with checksum verification;
  the release workflow.
- **v0.1.0:** first release. The pipeline worked on the first try. Creating the same release again
  on GitHub's website fails with "a release with the same tag name already exists", which is
  harmless.
- **PR #3 (the 1.0 batch):** `list`/`path`/`open`, Snap, unmounted drives kept, app-menu entry,
  `--release`, pre-releases, releases made on the website, the quiet `| head` fix, and the
  `version_newer` fix (plain `sort -V` ranked `1.0.0-rc.1` above `1.0.0`).
- **The 1.0.0 incident:** the rc.1 release was renamed to v1.0.0 on GitHub, and `Cargo.toml` was
  never bumped. So "1.0.0" contained the rc binary: older installers said "up to date", newer ones
  re-downloaded it on every run, and the real `v1.0.0` tag failed the version check.
- **PR #4:** fixed it by bumping to 1.0.0, and the installer now refuses a release whose binary
  reports a different version than its tag. The broken release was deleted and v1.0.0 re-tagged.
- **v1.0.0:** released and confirmed working by the maintainer.

## Testing notes

- 28 tests: unit tests for the parsers and search rules, plus integration tests that run the binary
  against fake Steam trees.
- The binary-format parser was checked against six real `shortcuts.vdf` files from the
  `steam-shortcut-editor` project's test fixtures (from 2017, before Steam wrote `appid`).
  Don't run code from downloaded repositories when checking things like this; read their test data only.
- The maintainer verified the real install and update on his machine. Steam Deck support is
  expected to work but hasn't been confirmed; the README says so.

## Roadmap

Everything below adds features without changing 1.0 behavior, so it fits 1.x releases.

**1.1: cleaning up old prefixes**
- Names for uninstalled games from `appcache/appinfo.vdf`, which has names for every app the client
  has seen. It's a binary format Valve has changed before, so use it only as a fallback that drops
  back to `Unknown`.
- `--orphans` (or an `orphans` command): list prefixes whose game isn't installed, with sizes and a
  total. Report only, never delete, because prefixes can contain saves.
- Folder icons (maintainer's request, **undecided**, see below).

**1.2: convenience**
- Links for `steamapps/shadercache/<appid>` in a second folder, with an option to turn it off.
- Instant refresh with a systemd `.path` unit watching the `compatdata` folders; the timer stays as
  a fallback.
- Shell completions for fish, bash and zsh.
- Maybe a terminal UI (`steam-prefix-links ui`).

**Distribution**
- AUR package `steam-prefix-links-bin` (Arch/CachyOS is the main audience).
- A screenshot of the folder in Dolphin for the README.

## Open questions

- **Folder icons.** Dolphin stores a folder's custom icon in a `.directory` file inside the folder.
  For our symlinks, that file would land inside Steam's prefix folder, which breaks rule 1 in
  AGENTS.md. Linux doesn't allow extended attributes on symlinks, so that doesn't help either. It's
  also unconfirmed whether Dolphin shows a custom icon through a symlink at all; the maintainer was
  asked to test with `/tmp/icontest`, and the result isn't recorded. Icon sources, best first:
  Steam's local files (`steam/games/*.ico`, `appcache/librarycache/<appid>/`), then SteamGridDB as
  an opt-in with the user's own API key. SteamGridDB needs network access, so it must stay optional.
  Needs the maintainer's decision before any work starts.
- Is ARM worth a build? Currently no: Steam on ARM Linux is rare. `--from-source` covers it.
