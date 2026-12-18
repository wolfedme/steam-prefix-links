//! steam-prefix-links: keep a folder of readable symlinks to Steam's Proton prefixes.
//!
//!     ~/Games/Proton Prefixes/ELDEN RING (1245620) -> …/steamapps/compatdata/1245620

mod steam;
mod sync;
mod vdf;

use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
steam-prefix-links - readable symlinks to your Steam Proton prefixes

Usage: steam-prefix-links [-o DIR] [--steam-root DIR]

Options:
  -o, --output DIR    folder for the links (default: ~/Games/Proton Prefixes)
      --steam-root DIR  Steam directory (default: auto-detect)
  -h, --help          show this help
  -V, --version       show version
";

fn main() -> ExitCode {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        eprintln!("HOME is not set");
        return ExitCode::FAILURE;
    };
    let mut output = home.join("Games/Proton Prefixes");
    let mut steam_root = None;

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
                    eprintln!("{flag} needs a value\n\n{HELP}");
                    return ExitCode::from(2);
                };
                if flag == "--steam-root" {
                    steam_root = Some(v)
                } else {
                    output = v
                }
            }
            _ => {
                eprintln!("unknown argument: {}\n\n{HELP}", a.to_string_lossy());
                return ExitCode::from(2);
            }
        }
    }

    let root = steam_root.or_else(|| steam::find_steam_root(&home));
    let Some(root) = root.filter(|r| r.join("steamapps").is_dir()) else {
        println!("No Steam installation found; nothing to do.");
        return ExitCode::SUCCESS;
    };

    let libraries = steam::find_libraries(&root);
    let names = steam::collect_names(&root, &libraries);
    let desired = steam::desired_links(&libraries, &names);
    match sync::sync_links(&output, &desired) {
        Ok((c, r)) => {
            println!(
                "{} prefixes in {} (+{c} / -{r})",
                desired.len(),
                output.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error updating {}: {e}", output.display());
            ExitCode::FAILURE
        }
    }
}
