use std::path::{Path, PathBuf};

#[cfg(feature = "toml")]
use toml_crate as toml;

pub type Result<T> = std::result::Result<T, Error>;

/// This type represents all possible errors that can occur when loading or
/// storing data from a configuration file.
#[derive(thiserror::Error, Debug)]
pub enum Error {
    /// An I/O error occurred while reading or writing the configuration file
    #[error("couldn't read or write config file `{path}`: {source}")]
    FileAccess {
        path: PathBuf,
        source: std::io::Error,
    },

    /// The file already exists and overwriting was not requested
    #[error("config file `{path}` already exists")]
    FileExists { path: PathBuf },

    /// There was an error while parsing the JSON data
    #[cfg(feature = "json")]
    #[error("couldn't parse JSON file: {0}")]
    Json(#[from] serde_json::Error),

    /// There was an error while parsing the TOML data
    #[cfg(feature = "toml")]
    #[error("couldn't parse TOML file: {0}")]
    Toml(#[from] TomlError),

    /// There was an error while parsing the XML data
    #[cfg(feature = "xml")]
    #[error("couldn't parse XML file: {0}")]
    Xml(#[from] XmlError),

    /// There was an error while parsing the YAML data
    #[cfg(feature = "yaml")]
    #[error("couldn't parse YAML file: {0}")]
    Yaml(#[from] yaml_serde::Error),

    /// There was an error while parsing the Ron data
    #[cfg(feature = "ron")]
    #[error("couldn't parse Ron file: {0}")]
    Ron(#[from] ron_crate::Error),

    /// There was an error while parsing or serializing the JSON5 data
    #[cfg(feature = "json5")]
    #[error("couldn't parse JSON5 file: {0}")]
    Json5(#[from] simd_json5::Error),

    /// The file extension names no enabled config format
    #[error("unsupported config format for `{path}` (unknown extension or disabled cargo feature)")]
    UnsupportedFormat { path: PathBuf },
}

impl Error {
    /// Build an [`Error::FileAccess`] for an I/O failure on `path`.
    #[must_use]
    pub fn file_access(path: &Path, source: std::io::Error) -> Self {
        Self::FileAccess {
            path: path.into(),
            source,
        }
    }
}

/// Merge two TOML errors into one
#[cfg(feature = "toml")]
#[derive(Debug, thiserror::Error)]
pub enum TomlError {
    /// TOML deserialization error
    #[error("Toml deserialization error: {0}")]
    DeserializationError(#[from] toml::de::Error),

    /// TOML serialization error
    #[error("Toml serialization error: {0}")]
    SerializationError(#[from] toml::ser::Error),
}

/// Merge two XML errors into one
#[cfg(feature = "xml")]
#[derive(Debug, thiserror::Error)]
pub enum XmlError {
    /// XML deserialization error
    #[error("Xml deserialization error: {0}")]
    DeserializationError(#[from] quick_xml::DeError),

    /// XML serialization error
    #[error("Xml serialization error: {0}")]
    SerializationError(#[from] quick_xml::SeError),
}
