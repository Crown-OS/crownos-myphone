//! The XDG user folders captures are saved into.

use std::path::{Path, PathBuf};

const USER_DIRS_FILE: &str = "user-dirs.dirs";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserDir {
    Pictures,
    Documents,
}

impl UserDir {
    const fn key(self) -> &'static str {
        match self {
            Self::Pictures => "XDG_PICTURES_DIR",
            Self::Documents => "XDG_DOCUMENTS_DIR",
        }
    }

    const fn fallback(self) -> &'static str {
        match self {
            Self::Pictures => "Pictures",
            Self::Documents => "Documents",
        }
    }

    /// The folder for the current user, from `$XDG_CONFIG_HOME/user-dirs.dirs`.
    #[must_use]
    pub fn locate(self) -> Option<PathBuf> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let config =
            std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
        let listing = std::fs::read_to_string(config.join(USER_DIRS_FILE)).unwrap_or_default();
        Some(self.resolve(&listing, &home))
    }

    /// The folder `listing` names, `$HOME` expanded; the English default when
    /// it names none.
    #[must_use]
    pub fn resolve(self, listing: &str, home: &Path) -> PathBuf {
        listing
            .lines()
            .filter_map(|line| line.trim().strip_prefix(self.key())?.strip_prefix('='))
            .map(|value| value.trim().trim_matches('"'))
            .find(|value| !value.is_empty())
            .map_or_else(
                || home.join(self.fallback()),
                |value| match value.strip_prefix("$HOME") {
                    Some(rest) => home.join(rest.trim_start_matches('/')),
                    None => PathBuf::from(value),
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_from_the_listing_with_home_expanded() {
        let listing = "# written by xdg-user-dirs-update\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\nXDG_DOCUMENTS_DIR=\"/srv/docs\"\n";
        let home = Path::new("/home/ada");
        assert_eq!(
            UserDir::Pictures.resolve(listing, home),
            Path::new("/home/ada/Bilder")
        );
        assert_eq!(
            UserDir::Documents.resolve(listing, home),
            Path::new("/srv/docs")
        );
        assert_eq!(
            UserDir::Pictures.resolve("", home),
            Path::new("/home/ada/Pictures")
        );
    }
}
