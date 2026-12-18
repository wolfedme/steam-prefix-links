//! Optional config file: `$XDG_CONFIG_HOME/steam-prefix-links/config` (default `~/.config/...`).
//!
//! ```text
//! # comments are allowed
//! output = ~/Games/Proton Prefixes
//! ```

use std::fs;
use std::path::{Path, PathBuf};

pub fn config_path(home: &Path, xdg_config_home: Option<PathBuf>) -> PathBuf {
    xdg_config_home
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("steam-prefix-links/config")
}

/// The `output` folder from the config file, if one is set.
pub fn read_output(config: &Path, home: &Path) -> Option<PathBuf> {
    parse_output(&fs::read_to_string(config).ok()?, home)
}

fn parse_output(text: &str, home: &Path) -> Option<PathBuf> {
    let mut found = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "output" {
            continue;
        }
        let v = value.trim();
        let v = v
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(v);
        found = match v {
            "" => None,
            "~" => Some(home.to_path_buf()),
            _ => Some(
                v.strip_prefix("~/")
                    .map_or_else(|| PathBuf::from(v), |r| home.join(r)),
            ),
        };
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_output_with_tilde_quotes_and_comments() {
        let h = Path::new("/home/max");
        assert_eq!(
            parse_output("# c\noutput = ~/My Prefixes\n", h),
            Some(h.join("My Prefixes"))
        );
        assert_eq!(
            parse_output("output=\"/mnt/a b\"", h),
            Some("/mnt/a b".into())
        );
        assert_eq!(parse_output("output = ~", h), Some(h.into()));
        assert_eq!(parse_output("output =", h), None);
        assert_eq!(parse_output("other = x\nnonsense", h), None);
        assert_eq!(
            parse_output("output = /a\noutput = /b", h),
            Some("/b".into())
        );
    }

    #[test]
    fn relative_xdg_is_ignored() {
        let h = Path::new("/home/max");
        assert_eq!(
            config_path(h, Some("rel".into())),
            h.join(".config/steam-prefix-links/config")
        );
        assert_eq!(
            config_path(h, Some("/x".into())),
            PathBuf::from("/x/steam-prefix-links/config")
        );
    }
}
