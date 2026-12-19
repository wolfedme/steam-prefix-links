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
        "snap/steam/common/.local/share/Steam",                // Snap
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

/// Libraries Steam knows about: the ones reachable now, and the ones listed in
/// libraryfolders.vdf whose drive isn't mounted at the moment.
pub struct Libraries {
    pub reachable: Vec<PathBuf>,
    pub unreachable: Vec<PathBuf>,
}

pub fn find_libraries(root: &Path) -> Libraries {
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
    let (mut reachable, mut unreachable) = (Vec::new(), Vec::new());
    for c in candidates {
        if !c.join("steamapps").is_dir() {
            if !unreachable.contains(&c) {
                unreachable.push(c);
            }
        } else if fs::canonicalize(&c).is_ok_and(|r| seen.insert(r)) {
            reachable.push(c);
        }
    }
    Libraries {
        reachable,
        unreachable,
    }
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

/// One Proton prefix.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefix {
    pub appid: String,
    /// Game name, or "Unknown" when no name was found.
    pub name: String,
    pub path: PathBuf,
}

impl Prefix {
    /// The file name of this prefix's link, e.g. `ELDEN RING (1245620)`.
    pub fn link_name(&self) -> String {
        format!("{} ({})", safe_name(&self.name), self.appid)
    }
}

/// Every prefix in the reachable libraries, sorted by name. If an appid has prefixes
/// in several libraries, the library where the game is installed wins, otherwise the first one found.
pub fn find_prefixes(libraries: &[PathBuf], names: &HashMap<String, String>) -> Vec<Prefix> {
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
    let mut prefixes: Vec<Prefix> = chosen
        .into_iter()
        .map(|(appid, path)| Prefix {
            name: names
                .get(&appid)
                .cloned()
                .unwrap_or_else(|| "Unknown".into()),
            appid,
            path,
        })
        .collect();
    prefixes.sort_by_cached_key(|p| (p.name.to_lowercase(), p.appid.len(), p.appid.clone()));
    prefixes
}

/// Prefixes matching a search: an exact app ID, else an exact name (any case),
/// else every name that contains all the words of the query (any case, any order).
pub fn find_matches<'a>(prefixes: &'a [Prefix], query: &str) -> Vec<&'a Prefix> {
    let q = query.trim().to_lowercase();
    if is_appid(&q) {
        let by_id: Vec<_> = prefixes.iter().filter(|p| p.appid == q).collect();
        if !by_id.is_empty() {
            return by_id;
        }
    }
    let exact: Vec<_> = prefixes
        .iter()
        .filter(|p| p.name.to_lowercase() == q)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    prefixes
        .iter()
        .filter(|p| {
            let name = p.name.to_lowercase();
            !words.is_empty() && words.iter().all(|w| name.contains(w))
        })
        .collect()
}

/// Link name → prefix directory.
pub fn desired_links(prefixes: &[Prefix]) -> BTreeMap<String, PathBuf> {
    prefixes
        .iter()
        .map(|p| (p.link_name(), p.path.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pf(appid: &str, name: &str) -> Prefix {
        Prefix {
            appid: appid.into(),
            name: name.into(),
            path: PathBuf::from(format!("/c/{appid}")),
        }
    }

    #[test]
    fn matching_rules() {
        let ps = [
            pf("1245620", "ELDEN RING"),
            pf("2622380", "ELDEN RING NIGHTREIGN"),
            pf("1091500", "Cyberpunk 2077"),
            pf("2077", "Some Game"),
        ];
        let ids = |q: &str| {
            find_matches(&ps, q)
                .iter()
                .map(|p| p.appid.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ids("elden ring"),
            ["1245620"],
            "exact name wins over longer names"
        );
        assert_eq!(ids("elden"), ["1245620", "2622380"]);
        assert_eq!(ids("nightreign elden"), ["2622380"], "words in any order");
        assert_eq!(ids("2077"), ["2077"], "exact app ID wins");
        assert_eq!(ids("cyber 2077"), ["1091500"]);
        assert_eq!(ids("1091500"), ["1091500"]);
        assert!(ids("zzz").is_empty());
        assert!(ids("   ").is_empty());
    }

    #[test]
    fn safe_name_cleanup() {
        assert_eq!(safe_name("AC/DC: Live\0"), "AC-DC: Live");
        assert_eq!(safe_name("  ワンダと巨像  "), "ワンダと巨像");
        assert_eq!(safe_name("...hidden"), "hidden");
        assert_eq!(safe_name("\n"), "Unknown");
        assert!(safe_name(&"é".repeat(300)).len() <= MAX_NAME_BYTES);
    }
}
