//! Finding Steam, its libraries, game names and prefixes. Read-only.

use crate::vdf;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_NAME_BYTES: usize = 200;

pub fn find_steam_root(home: &Path) -> Option<PathBuf> {
    [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/root",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam", // Flatpak
    ]
    .iter()
    .map(|p| home.join(p))
    .find(|p| p.join("steamapps").is_dir())
}

fn read_text(p: &Path) -> String {
    fs::read(p)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// The Steam root plus every library in libraryfolders.vdf that is currently reachable.
pub fn find_libraries(root: &Path) -> Vec<PathBuf> {
    let vdf = vdf::parse_text(&read_text(&root.join("steamapps/libraryfolders.vdf")));
    let mut candidates = vec![root.to_path_buf()];
    if let Some(folders) = vdf.map("libraryfolders") {
        for v in folders.values() {
            if let vdf::Value::Map(m) = v {
                if let Some(p) = m.str("path") {
                    candidates.push(PathBuf::from(p));
                }
            }
        }
    }
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|c| c.join("steamapps").is_dir())
        .filter(|c| fs::canonicalize(c).map(|r| seen.insert(r)).unwrap_or(false))
        .collect()
}

/// appid → game name, from app manifests in every library and non-Steam shortcuts.
pub fn collect_names(root: &Path, libraries: &[PathBuf]) -> HashMap<String, String> {
    let mut names = HashMap::new();
    for lib in libraries {
        let Ok(entries) = fs::read_dir(lib.join("steamapps")) else {
            continue;
        };
        let mut manifests: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("appmanifest_") && n.ends_with(".acf"))
            })
            .collect();
        manifests.sort();
        for m in manifests {
            let doc = vdf::parse_text(&read_text(&m));
            let Some(state) = doc.map("appstate") else {
                continue;
            };
            let (Some(id), Some(name)) = (state.str("appid"), state.str("name")) else {
                continue;
            };
            if is_appid(id) && !name.trim().is_empty() {
                names
                    .entry(id.to_string())
                    .or_insert_with(|| name.to_string());
            }
        }
    }
    if let Ok(users) = fs::read_dir(root.join("userdata")) {
        let mut files: Vec<_> = users
            .flatten()
            .map(|u| u.path().join("config/shortcuts.vdf"))
            .collect();
        files.sort();
        for f in files {
            if let Ok(data) = fs::read(&f) {
                for (id, name) in vdf::parse_shortcuts(&data) {
                    names.entry(id).or_insert(name);
                }
            }
        }
    }
    names
}

fn is_appid(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Turn a game title into a single valid file name, keeping Unicode.
pub fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c == '/' {
                '-'
            } else if c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut s = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.trim_start_matches('.').trim().to_string();
    while s.len() > MAX_NAME_BYTES {
        s.pop();
    }
    let s = s.trim_end().to_string();
    if s.is_empty() {
        "Unknown".into()
    } else {
        s
    }
}

/// Link name → prefix directory. If an appid has prefixes in several libraries,
/// the library where the game is installed wins, otherwise the first one found.
pub fn desired_links(
    libraries: &[PathBuf],
    names: &HashMap<String, String>,
) -> BTreeMap<String, PathBuf> {
    let mut chosen: BTreeMap<String, PathBuf> = BTreeMap::new();
    for lib in libraries {
        let Ok(entries) = fs::read_dir(lib.join("steamapps/compatdata")) else {
            continue;
        };
        for e in entries.flatten() {
            let Some(id) = e.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !is_appid(&id) || !e.path().is_dir() {
                continue;
            }
            let installed_here = lib.join(format!("steamapps/appmanifest_{id}.acf")).exists();
            if installed_here || !chosen.contains_key(&id) {
                chosen.insert(id, e.path());
            }
        }
    }
    chosen
        .into_iter()
        .map(|(id, p)| {
            let name = names.get(&id).map_or("Unknown", String::as_str);
            (format!("{} ({id})", safe_name(name)), p)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_cleanup() {
        assert_eq!(safe_name("AC/DC: Live\0"), "AC-DC: Live");
        assert_eq!(safe_name("  ワンダと巨像  "), "ワンダと巨像");
        assert_eq!(safe_name("...hidden"), "hidden");
        assert_eq!(safe_name("\n"), "Unknown");
        assert!(safe_name(&"é".repeat(300)).len() <= MAX_NAME_BYTES);
    }
}
