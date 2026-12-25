# AGENTS.md

Instructions for AI agents working on this repository. For the why behind these rules,
past decisions and the roadmap, read [CONTEXT.md](CONTEXT.md) too.

## What this is

`steam-prefix-links` keeps a folder of readable symlinks to Steam's Proton prefixes, for example
`~/Games/Proton Prefixes/ELDEN RING (1245620)` pointing to `…/steamapps/compatdata/1245620`.
It's a single static Rust binary plus a systemd user timer, installed with a `curl | bash` one-liner.

## Rules that must not be broken

1. **Never write into Steam's folders.** The tool only reads Steam's files. In its own output
   folder it only ever removes symlinks, never real files or folders. Any feature that would
   write into `steamapps/` or a prefix needs the maintainer's explicit approval first.
2. **No runtime dependencies.** The released binary is statically linked (musl) and must stay that
   way. Don't add crates without a strong reason. There are none today: VDF parsing, argument
   parsing and config parsing are all hand-written with only the standard library.
3. **Offline.** The binary makes no network requests. Only `install.sh` talks to GitHub.
4. **Stable interface since 1.0.** These are promises to users; don't change them in a minor release:
   - the link name format `Name (appid)`,
   - the config file `~/.config/steam-prefix-links/config` (`output = "…"`),
   - the commands (`sync`, `list`, `path`, `open`) and options (`-o/--output`, `--steam-root`),
   - the tab-separated output of `list` (name, app ID, path),
   - the installer options (`-o`, `--release`, `--from-source`, `--uninstall`).
5. **Unobtrusive.** Nothing that shows up where the user didn't ask for it. For example, a Dolphin
   right-click menu was rejected because it can't be limited to one folder.

## Layout

```
src/main.rs      command-line parsing, the commands, output messages
src/steam.rs     finding Steam, libraries, game names, prefixes; search rules for `path`
src/vdf.rs       parsers for Valve's text KeyValues (.acf/.vdf) and binary shortcuts.vdf
src/sync.rs      making the output folder match the wanted links
src/config.rs    the optional config file
tests/cli.rs     integration tests that run the real binary against a fake Steam folder
install.sh       installer, updater and uninstaller (works piped from curl)
systemd/         user service + timer (1 min after login, then daily)
.github/workflows/ci.yml       fmt, clippy, tests, shellcheck on every push and PR
.github/workflows/release.yml  builds and publishes releases from v* tags
```

## Commands

```sh
cargo test --locked                          # all unit + integration tests
cargo clippy --all-targets -- -D warnings    # must be clean
cargo fmt --check                            # must be clean
shellcheck install.sh                        # must be clean
actionlint .github/workflows/*.yml           # if you touch workflows (pip install actionlint-py)
./install.sh --from-source                   # install a local build for manual testing
```

CI runs all of these except actionlint. Run them before every commit.

## How to work here

- **Test first.** Write the failing test, watch it fail, then fix it. Integration tests in
  `tests/cli.rs` build a fake Steam tree in a temp folder (`fake()`, `real_layout()`); reuse those.
- **Testing `install.sh`:** run it piped (`cat install.sh | setsid -w bash -s -- ARGS`) in a throwaway
  `HOME`, with a stub `systemctl` in `PATH`. Point it at a fake GitHub with
  `STEAM_PREFIX_LINKS_REPO=http://127.0.0.1:PORT`. The fake only needs `/releases/latest`
  (a 302 to `/releases/tag/<tag>`) and `/releases/download/<tag>/<file>`, answering HEAD and GET.
  Don't put `</dev/null` after a piped `bash`: it replaces the script on stdin and nothing runs.
- **Keep `install.sh` safe to pipe:** all logic stays inside `main()`, called on the last line, so a
  half-downloaded script never runs partially. Read prompts from `/dev/tty`, not stdin.
- **Version comparisons in shell:** use `version_newer` in `install.sh`, never plain `sort -V`,
  which ranks `1.0.0-rc.1` above `1.0.0`.
- **Shell style:** bash, `set -euo pipefail`, shellcheck clean. To match a literal `~/`, write
  `\~/*`, not `"~/"*`, which shellcheck flags.

## Git, commits and pull requests

- **Commits are authored and committed as the maintainer**, `Maximilian Wolf <github@wolf-max.com>`.
  Set `git config user.name` and `user.email` in your clone. No AI author, committer or
  `Co-authored-by` lines.
- Work on a branch and open a PR against `main`; never push to `main` directly. One topic per PR.
- The GitHub integration used so far can push branches but **can't open PRs** (403). If that
  happens, give the maintainer a prefilled link instead:
  `https://github.com/wolfedme/steam-prefix-links/compare/main...BRANCH?expand=1&title=…&body=…`
  with the title and body URL-encoded.
- PR descriptions: what changed, how it was tested, and what was **not** tested.

## Releasing

1. Set `version` in `Cargo.toml` and run `cargo build` so `Cargo.lock` updates. Merge to `main`.
2. Tag: `git tag vX.Y.Z && git push origin vX.Y.Z`, or create the release with a new tag on GitHub.
3. `release.yml` checks that the tag matches `Cargo.toml`, runs the tests, builds a static
   x86_64-musl binary, and attaches `steam-prefix-links-x86_64-unknown-linux-musl.tar.gz`
   (binary, units, LICENSE, README) plus `SHA256SUMS`. That takes about two minutes.
- Tags with a hyphen (`v1.1.0-rc.1`) become pre-releases. The install command ignores them unless
  someone passes `--release TAG`.
- **Never rename a release candidate into the final release on GitHub.** Its binary still reports
  the rc version, and the installer refuses to install such a release. Bump the version and make a
  new tag instead. This happened once with 1.0.0; see CONTEXT.md.
- To rebuild the files for an existing tag: Actions → Release → Run workflow, enter the tag.
- Publishing a release or pushing a tag is public. Ask the maintainer before doing it.
