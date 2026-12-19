//! Making the output folder match the wanted links. Only symlinks are ever removed.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq)]
pub struct Stats {
    pub created: usize,
    pub removed: usize,
    /// Links left alone because they point into a library whose drive isn't mounted.
    pub kept: usize,
}

/// Make `out` match `desired`. Links pointing into one of `unmounted` are kept
/// (unless their name is wanted for something else), so they survive a drive that mounts late.
pub fn sync_links(
    out: &Path,
    desired: &BTreeMap<String, PathBuf>,
    unmounted: &[PathBuf],
) -> io::Result<Stats> {
    fs::create_dir_all(out)?;
    let mut stats = Stats::default();
    for e in fs::read_dir(out)?.flatten() {
        if !e.file_type().is_ok_and(|t| t.is_symlink()) {
            continue; // the user's own files and folders are never touched
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let current = fs::read_link(e.path()).ok();
        let wanted = desired.get(&name);
        if wanted.is_some() && wanted == current.as_ref() {
            continue;
        }
        let on_unmounted_drive = current
            .as_ref()
            .is_some_and(|c| unmounted.iter().any(|lib| c.starts_with(lib)));
        if wanted.is_none() && on_unmounted_drive {
            stats.kept += 1;
            continue;
        }
        fs::remove_file(e.path())?;
        stats.removed += 1;
    }
    for (name, target) in desired {
        let link = out.join(name);
        if fs::symlink_metadata(&link).is_ok() {
            continue; // correct link already there, or a user's file with that name
        }
        symlink(target, &link)?;
        stats.created += 1;
    }
    Ok(stats)
}
