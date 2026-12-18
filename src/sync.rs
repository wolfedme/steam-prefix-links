//! Making the output folder match the wanted links. Only symlinks are ever removed.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// Returns (created, removed).
pub fn sync_links(out: &Path, desired: &BTreeMap<String, PathBuf>) -> io::Result<(usize, usize)> {
    fs::create_dir_all(out)?;
    let (mut created, mut removed) = (0, 0);
    for e in fs::read_dir(out)?.flatten() {
        if !e.file_type().is_ok_and(|t| t.is_symlink()) {
            continue; // the user's own files and folders are never touched
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let keep = desired
            .get(&name)
            .is_some_and(|t| fs::read_link(e.path()).is_ok_and(|cur| &cur == t));
        if !keep {
            fs::remove_file(e.path())?;
            removed += 1;
        }
    }
    for (name, target) in desired {
        let link = out.join(name);
        if fs::symlink_metadata(&link).is_ok() {
            continue; // correct link already there, or a user's file with that name
        }
        symlink(target, &link)?;
        created += 1;
    }
    Ok((created, removed))
}
