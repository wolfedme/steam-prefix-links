//! steam-prefix-links: keep a folder of readable symlinks to Steam's Proton prefixes.
//!
//!     ~/Games/Proton Prefixes/ELDEN RING (1245620) -> …/steamapps/compatdata/1245620

mod config;
mod steam;
mod sync;
mod vdf;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const HELP: &str = "\
steam-prefix-links - readable symlinks to your Steam Proton prefixes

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
";

enum Cmd {
    Sync,
    List,
    Path(String),
    Open(Option<String>),
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("{msg}\n\n{HELP}");
    ExitCode::from(2)
}

/// Rust ignores SIGPIPE, so writing into a closed pipe (`... | head`) would panic.
/// Restore the default so we exit quietly like other command-line tools.
fn default_sigpipe() {
    extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
    }
    const SIGPIPE: i32 = 13;
    const SIG_DFL: usize = 0;
    // SAFETY: setting a signal's disposition to the default, before any threads exist.
    unsafe {
        signal(SIGPIPE, SIG_DFL);
    }
}

fn main() -> ExitCode {
    default_sigpipe();
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        eprintln!("HOME is not set");
        return ExitCode::FAILURE;
    };
    let mut output = None;
    let mut steam_root = None;
    let mut words: Vec<String> = Vec::new();

    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("-h" | "--help") => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            Some("-V" | "--version") => {
                println!("steam-prefix-links {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            Some(flag @ ("-o" | "--output" | "--steam-root")) => {
                let Some(v) = args.next().map(PathBuf::from) else {
                    return usage_error(&format!("{flag} needs a value"));
                };
                if flag == "--steam-root" {
                    steam_root = Some(v)
                } else {
                    output = Some(v)
                }
            }
            Some(s) if s.starts_with('-') && s.len() > 1 => {
                return usage_error(&format!("unknown option: {s}"));
            }
            Some(s) => words.push(s.to_owned()),
            None => return usage_error(&format!("invalid argument: {}", a.to_string_lossy())),
        }
    }

    let query = |w: &[String]| Some(w.join(" ")).filter(|q| !q.trim().is_empty());
    let cmd = match words.split_first() {
        None => Cmd::Sync,
        Some((c, rest)) => match (c.as_str(), rest) {
            ("sync", []) => Cmd::Sync,
            ("list", []) => Cmd::List,
            ("path", rest) => match query(rest) {
                Some(q) => Cmd::Path(q),
                None => return usage_error("path needs a game name or app ID"),
            },
            ("open", rest) => Cmd::Open(query(rest)),
            ("sync" | "list", _) => return usage_error(&format!("{c} takes no arguments")),
            _ => return usage_error(&format!("unknown command: {c}")),
        },
    };

    let output = output.unwrap_or_else(|| {
        let cfg = config::config_path(
            &home,
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        );
        config::read_output(&cfg, &home).unwrap_or_else(|| home.join("Games/Proton Prefixes"))
    });

    let root = steam_root
        .or_else(|| steam::find_steam_root(&home))
        .filter(|r| r.join("steamapps").is_dir());
    let scan = root.map(|root| {
        let libs = steam::find_libraries(&root);
        let names = steam::collect_names(&root, &libs.reachable);
        let prefixes = steam::find_prefixes(&libs.reachable, &names);
        (libs, prefixes)
    });
    const NO_STEAM: &str = "No Steam installation found";

    match cmd {
        Cmd::Sync => match &scan {
            None => {
                println!("{NO_STEAM}; nothing to do.");
                ExitCode::SUCCESS
            }
            Some((libs, prefixes)) => sync(&output, libs, prefixes),
        },
        Cmd::List => {
            let Some((_, prefixes)) = &scan else {
                eprintln!("{NO_STEAM}.");
                return ExitCode::SUCCESS;
            };
            for p in prefixes {
                println!("{}\t{}\t{}", p.name, p.appid, p.path.display());
            }
            ExitCode::SUCCESS
        }
        Cmd::Path(q) => {
            let Some((_, prefixes)) = &scan else {
                eprintln!("{NO_STEAM}.");
                return ExitCode::FAILURE;
            };
            match pick(prefixes, &q) {
                Some(p) => {
                    println!("{}", p.path.display());
                    ExitCode::SUCCESS
                }
                None => ExitCode::FAILURE,
            }
        }
        Cmd::Open(q) => {
            let target = match (&scan, q) {
                (Some((libs, prefixes)), None) => {
                    if sync(&output, libs, prefixes) != ExitCode::SUCCESS {
                        return ExitCode::FAILURE;
                    }
                    output.clone()
                }
                (None, None) => {
                    eprintln!("{NO_STEAM}; opening the links folder anyway.");
                    if let Err(e) = std::fs::create_dir_all(&output) {
                        eprintln!("error creating {}: {e}", output.display());
                        return ExitCode::FAILURE;
                    }
                    output.clone()
                }
                (Some((libs, prefixes)), Some(q)) => {
                    let _ = sync(&output, libs, prefixes);
                    match pick(prefixes, &q) {
                        Some(p) => p.path.clone(),
                        None => return ExitCode::FAILURE,
                    }
                }
                (None, Some(_)) => {
                    eprintln!("{NO_STEAM}.");
                    return ExitCode::FAILURE;
                }
            };
            open_in_file_manager(&target)
        }
    }
}

fn sync(output: &Path, libs: &steam::Libraries, prefixes: &[steam::Prefix]) -> ExitCode {
    let desired = steam::desired_links(prefixes);
    match sync::sync_links(output, &desired, &libs.unreachable) {
        Ok(s) => {
            let kept = if s.kept > 0 {
                format!(", kept {} on drives that aren't mounted", s.kept)
            } else {
                String::new()
            };
            println!(
                "{} prefixes in {} (+{} / -{}){kept}",
                desired.len(),
                output.display(),
                s.created,
                s.removed
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error updating {}: {e}", output.display());
            ExitCode::FAILURE
        }
    }
}

/// The single prefix matching `query`, or None after explaining why on stderr.
fn pick<'a>(prefixes: &'a [steam::Prefix], query: &str) -> Option<&'a steam::Prefix> {
    let matches = steam::find_matches(prefixes, query);
    match matches.as_slice() {
        [one] => Some(one),
        [] => {
            eprintln!("no prefix matches \"{query}\" (see `steam-prefix-links list`)");
            None
        }
        several => {
            eprintln!("\"{query}\" matches several prefixes; be more specific:");
            for p in several {
                eprintln!("  {}", p.link_name());
            }
            None
        }
    }
}

fn open_in_file_manager(target: &Path) -> ExitCode {
    match Command::new("xdg-open")
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("couldn't run xdg-open to open {}: {e}", target.display());
            ExitCode::FAILURE
        }
    }
}
