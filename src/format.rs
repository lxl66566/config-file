use std::{ffi::OsStr, fmt, path::Path, str::FromStr};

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
    /// The canonical file extension of this format, without the leading dot.
    ///
    /// Yaml resolves to "yaml"; "yml" is accepted by
    /// [`from_extension`][Self::from_extension] but not returned here.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Json5 => "json5",
            Self::Toml => "toml",
            Self::Xml => "xml",
            Self::Yaml => "yaml",
            Self::Ron => "ron",
        }
    }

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
    #[must_use]
    pub fn from_path(path: &Path) -> Option<Self> {
        Self::from_extension(path.extension().and_then(OsStr::to_str)?)
    }
}

impl fmt::Display for ConfigFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.extension())
    }
}

/// Returned when parsing a string that names no enabled format.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown config format `{0}`, or its cargo feature is not enabled")]
pub struct UnknownFormatError(pub String);

impl FromStr for ConfigFormat {
    type Err = UnknownFormatError;

    /// Parse a format name, i.e. its file extension, case-insensitively
    /// ("toml", "JSON" ...). A format whose cargo feature is disabled does
    /// not parse.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_extension(s).ok_or_else(|| UnknownFormatError(s.to_string()))
    }
}
