use std::{ffi::OsStr, path::Path};

/// Format of configuration file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigFormat {
    Json,
    Json5,
    Toml,
    Xml,
    Yaml,
    Ron,
}

impl ConfigFormat {
    /// Get the [`ConfigFormat`] from a file extension
    #[must_use]
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension {
            #[cfg(feature = "json")]
            e if e.eq_ignore_ascii_case("json") => Some(Self::Json),
            #[cfg(feature = "json5")]
            e if e.eq_ignore_ascii_case("json5") => Some(Self::Json5),
            #[cfg(feature = "toml")]
            e if e.eq_ignore_ascii_case("toml") => Some(Self::Toml),
            #[cfg(feature = "xml")]
            e if e.eq_ignore_ascii_case("xml") => Some(Self::Xml),
            #[cfg(feature = "yaml")]
            e if e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml") => {
                Some(Self::Yaml)
            },
            #[cfg(feature = "ron")]
            e if e.eq_ignore_ascii_case("ron") => Some(Self::Ron),
            _ => None,
        }
    }

    /// Get the [`ConfigFormat`] from a path
    pub fn from_path(path: &Path) -> Option<Self> {
        Self::from_extension(path.extension().and_then(OsStr::to_str)?)
    }
}
