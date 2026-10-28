use std::{
    fmt::{self, Debug},
    fs::{File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

use serde::Serialize;
#[cfg(feature = "toml")]
use toml_crate as toml;

#[cfg(feature = "toml")]
use crate::error::TomlError;
#[cfg(feature = "xml")]
use crate::error::XmlError;
use crate::{
    ConfigFormat,
    error::{Error, Result},
};

/// Trait for storing a struct into a configuration file.
/// This trait is automatically implemented when [`serde::Serialize`] is.
pub trait StoreConfigFile: Serialize {
    /// Store config file to path with specific format, do not use extension to
    /// determine. If the file already exists, the config file
    /// will be overwritten.
    ///
    /// Parent directories are created automatically if they don't exist.
    ///
    /// # Errors
    ///
    /// - Returns [`Error::FileAccess`] if the file cannot be written.
    /// - Returns [`Error::UnsupportedFormat`] if the file extension is not supported.
    /// - Returns `Error::<Format>` if serialization to file fails.
    fn store_with_specific_format(
        &self,
        path: impl AsRef<Path>,
        config_type: ConfigFormat,
    ) -> Result<()>;

    /// Store config file to path. If the file already exists, the config file
    /// will be overwritten.
    ///
    /// Parent directories are created automatically if they don't exist.
    ///
    /// # Errors
    ///
    /// - Returns [`Error::UnsupportedFormat`] if the file extension is not supported.
    /// - Returns `Error::<Format>` if serialization to file fails.
    fn store(&self, path: impl AsRef<Path>) -> Result<()>
    where
        Self: Sized,
    {
        let path = path.as_ref();
        let config_type = ConfigFormat::from_path(path).ok_or(Error::UnsupportedFormat)?;
        self.store_with_specific_format(path, config_type)
    }

    /// Returns a [`StoreBuilder`] for storing `self` with full control over
    /// [`pretty`][StoreBuilder::pretty], [`overwrite`][StoreBuilder::overwrite]
    /// and [`format`][StoreBuilder::format]. Finish the chain with
    /// [`StoreBuilder::execute`].
    ///
    /// Defaults match [`StoreConfigFile::store`]: pretty on, overwrite on,
    /// format auto-detected from the path extension.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use config_file2::StoreConfigFile;
    /// use serde::Serialize;
    ///
    /// #[derive(Serialize)]
    /// struct Config;
    ///
    /// Config
    ///     .store_opts("/tmp/config.json")
    ///     .pretty(false)
    ///     .overwrite(false)
    ///     .execute()
    ///     .unwrap();
    /// ```
    fn store_opts(&self, path: impl AsRef<Path>) -> StoreBuilder<'_, Self>
    where
        Self: Sized,
    {
        StoreBuilder::new(self, path)
    }
}

impl<C: Serialize> StoreConfigFile for C {
    fn store_with_specific_format(
        &self,
        path: impl AsRef<Path>,
        config_type: ConfigFormat,
    ) -> Result<()> {
        store_impl(self, path.as_ref(), config_type, true, true)
    }
}

/// A struct that knows the path it stores itself at.
///
/// Implement [`Storable::path`] to give your type an intrinsic config path,
/// then use [`Storable::save`] / [`Storable::save_opts`] to write it without
/// passing a path every call.
///
/// `Storable` intentionally uses method names (`save`, `save_opts`) that differ
/// from [`StoreConfigFile`] (`store`, `store_opts`), so importing both traits
/// never causes method-name ambiguity on types that implement both.
pub trait Storable: Serialize + Sized {
    /// The path this struct stores itself at.
    fn path(&self) -> impl AsRef<Path>;

    /// Save this struct to its [`path`][Storable::path] with default options
    /// (pretty on, overwrite on, format auto-detected from the extension).
    ///
    /// Parent directories are created automatically if they don't exist.
    ///
    /// # Errors
    ///
    /// - Returns [`Error::UnsupportedFormat`] if the file extension is not supported.
    /// - Returns `Error::<Format>` if serialization to file fails.
    fn save(&self) -> Result<()> {
        StoreConfigFile::store(self, self.path())
    }

    /// Returns a [`StoreBuilder`] bound to this struct's
    /// [`path`][Storable::path], for full control over
    /// [`pretty`][StoreBuilder::pretty], [`overwrite`][StoreBuilder::overwrite]
    /// and [`format`][StoreBuilder::format]. Finish with
    /// [`StoreBuilder::execute`].
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::path::{Path, PathBuf};
    ///
    /// use config_file2::Storable;
    /// use serde::Serialize;
    ///
    /// #[derive(Serialize)]
    /// struct Config;
    ///
    /// impl Storable for Config {
    ///     fn path(&self) -> impl AsRef<Path> {
    ///         PathBuf::from("/tmp/config.json")
    ///     }
    /// }
    ///
    /// Config.save_opts().pretty(false).execute().unwrap();
    /// ```
    fn save_opts(&self) -> StoreBuilder<'_, Self> {
        StoreBuilder::new(self, self.path())
    }
}

/// Create `path`'s parent directory if it is missing. An empty parent (a bare
/// file name) is skipped.
#[allow(unused)]
fn create_parent_dir(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

/// Open a file for writing, truncating it if it already exists. Parent
/// directories are created automatically.
#[allow(unused)]
fn open_write_file(path: &Path) -> Result<File> {
    create_parent_dir(path)?;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(Error::FileAccess)
}

/// Open a file for writing, atomically failing with [`Error::FileExists`] if it
/// already exists (no TOCTOU window). Parent directories are created
/// automatically.
#[allow(unused)]
fn open_create_new_file(path: &Path) -> Result<File> {
    create_parent_dir(path)?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                Error::FileExists
            } else {
                Error::FileAccess(e)
            }
        })
}

/// Serialize `value` to `path` in the given `config_type`.
///
/// `pretty` selects pretty-printing where the format supports it
/// (json/json5/toml/ron); other formats ignore it. When `overwrite` is `true`, an
/// existing file is replaced; when `false`, [`Error::FileExists`] is returned
/// if it already exists.
///
/// With the `atomic` feature enabled the payload is written to a temporary file
/// in the target's directory and renamed into place only once serialization
/// succeeds, so a crash or serialization error never truncates or corrupts an
/// existing config file. Without it the target is written in place.
#[allow(unused)]
fn store_impl<S: Serialize>(
    value: &S,
    path: &Path,
    config_type: ConfigFormat,
    pretty: bool,
    overwrite: bool,
) -> Result<()> {
    match config_type {
        #[cfg(feature = "json")]
        ConfigFormat::Json => {
            let mut sink = open_sink(path, overwrite)?;
            if pretty {
                serde_json::to_writer_pretty(&mut sink, value)
            } else {
                serde_json::to_writer(&mut sink, value)
            }
            // An error raised while writing to the sink is an IO failure, not a
            // JSON problem.
            .map_err(|e| match e.classify() {
                serde_json::error::Category::Io => {
                    Error::FileAccess(std::io::Error::from(e))
                },
                _ => Error::Json(e),
            })?;
            finalize_sink(sink, path, overwrite)
        },
        #[cfg(feature = "json5")]
        ConfigFormat::Json5 => {
            let mut sink = open_sink(path, overwrite)?;
            let serialized = if pretty {
                simd_json5::typed::to_string_pretty(value)
            } else {
                simd_json5::typed::to_string(value)
            }?;
            sink.write_all(serialized.as_bytes())?;
            finalize_sink(sink, path, overwrite)
        },
        #[cfg(feature = "toml")]
        ConfigFormat::Toml => {
            let mut sink = open_sink(path, overwrite)?;
            let serialized =
                if pretty { toml::to_string_pretty(value) } else { toml::to_string(value) };
            sink.write_all(
                serialized
                    .map_err(TomlError::SerializationError)?
                    .as_bytes(),
            )?;
            finalize_sink(sink, path, overwrite)
        },
        #[cfg(feature = "xml")]
        ConfigFormat::Xml => {
            let mut sink = open_sink(path, overwrite)?;
            sink.write_all(
                quick_xml::se::to_string(value)
                    .map_err(XmlError::SerializationError)?
                    .as_bytes(),
            )?;
            finalize_sink(sink, path, overwrite)
        },
        #[cfg(feature = "yaml")]
        ConfigFormat::Yaml => {
            let mut sink = open_sink(path, overwrite)?;
            yaml_serde::to_writer(&mut sink, value).map_err(Error::Yaml)?;
            finalize_sink(sink, path, overwrite)
        },
        #[cfg(feature = "ron")]
        ConfigFormat::Ron => {
            let mut sink = open_sink(path, overwrite)?;
            let serialized = if pretty {
                ron_crate::ser::to_string_pretty(value, ron_crate::ser::PrettyConfig::default())
            } else {
                ron_crate::ser::to_string(value)
            }?;
            sink.write_all(serialized.as_bytes())?;
            finalize_sink(sink, path, overwrite)
        },
        #[allow(unreachable_patterns)]
        _ => Err(Error::UnsupportedFormat),
    }
}

/// Write target that transparently supports optional atomic writes.
///
/// Without the `atomic` feature a [`Sink`] is always [`Sink::Plain`]: a normal
/// [`File`] opened with truncate (overwrite) or create-new semantics. With the
/// feature enabled it is instead [`Sink::Temp`], a [`tempfile::NamedTempFile`]
/// created in the target file's directory and renamed into place by
/// [`Sink::finalize`], so readers never observe a partially-written file.
#[allow(unused)]
enum Sink {
    Plain(File),
    #[cfg(feature = "atomic")]
    Temp(tempfile::NamedTempFile),
}

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(file) => file.write(buf),
            #[cfg(feature = "atomic")]
            Self::Temp(tmp) => tmp.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Plain(file) => file.flush(),
            #[cfg(feature = "atomic")]
            Self::Temp(tmp) => tmp.flush(),
        }
    }
}

impl Sink {
    /// Commit a finished write.
    ///
    /// For a plain file this is a no-op (the file is closed on drop). For an
    /// atomic sink it renames the temporary file into `path`: atomically
    /// replacing any existing file when `overwrite` is `true`, or failing with
    /// [`Error::FileExists`] when `false`. If this returns an error the
    /// temporary file is removed, leaving the original target untouched.
    #[allow(unused)]
    fn finalize(self, path: &Path, overwrite: bool) -> Result<()> {
        match self {
            Self::Plain(_) => Ok(()),
            #[cfg(feature = "atomic")]
            Self::Temp(tmp) => {
                let result =
                    if overwrite { tmp.persist(path) } else { tmp.persist_noclobber(path) };
                result
                    .map_err(|tempfile::PersistError { error, .. }| {
                        if !overwrite && error.kind() == std::io::ErrorKind::AlreadyExists {
                            Error::FileExists
                        } else {
                            Error::FileAccess(error)
                        }
                    })
                    .map(|_| ())
            },
        }
    }
}

/// Open a buffered [`Sink`] for writing `path`.
///
/// The sink is wrapped in a [`BufWriter`] because serializer output arrives in
/// many small chunks; writing them straight to the file is syscall-bound
/// (measured ~350x slower for a 4MB pretty JSON).
///
/// When the `atomic` feature is enabled the sink is a temporary file created in
/// the same directory as `path` (so the final rename stays on one filesystem),
/// and parent directories are created up front. Otherwise a plain file is
/// opened directly with truncate or create-new semantics depending on
/// `overwrite`.
#[allow(unused)]
fn open_sink(path: &Path, overwrite: bool) -> Result<BufWriter<Sink>> {
    #[cfg(feature = "atomic")]
    {
        create_parent_dir(path)?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        Ok(BufWriter::new(Sink::Temp(tempfile::NamedTempFile::new_in(
            dir,
        )?)))
    }
    #[cfg(not(feature = "atomic"))]
    {
        let file = if overwrite { open_write_file(path)? } else { open_create_new_file(path)? };
        Ok(BufWriter::new(Sink::Plain(file)))
    }
}

/// Flush a sink opened by [`open_sink`] and commit it.
///
/// The buffered data is flushed into the underlying sink before
/// [`Sink::finalize`] commits it; a failed flush reports [`Error::FileAccess`]
/// and drops any temporary file, leaving the original target untouched.
#[allow(unused)]
fn finalize_sink(sink: BufWriter<Sink>, path: &Path, overwrite: bool) -> Result<()> {
    let mut sink = sink;
    sink.flush()?;
    match sink.into_inner() {
        Ok(sink) => sink.finalize(path, overwrite),
        Err(e) => Err(Error::FileAccess(e.into_error())),
    }
}

/// Builder for storing a value with fine-grained options.
///
/// Created via [`StoreConfigFile::store_opts`]. Configure with
/// [`pretty`][StoreBuilder::pretty], [`overwrite`][StoreBuilder::overwrite] and
/// [`format`][StoreBuilder::format], then call
/// [`execute`][StoreBuilder::execute] to write the file.
///
/// Defaults: pretty on, overwrite on, format auto-detected from the path
/// extension (i.e. the same behavior as [`StoreConfigFile::store`]).
#[must_use]
pub struct StoreBuilder<'a, T: Sized + Serialize> {
    value: &'a T,
    path: PathBuf,
    pretty: bool,
    overwrite: bool,
    config_format: Option<ConfigFormat>,
}

impl<T: Sized + Serialize> Debug for StoreBuilder<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoreBuilder")
            .field("path", &self.path)
            .field("pretty", &self.pretty)
            .field("overwrite", &self.overwrite)
            .field("config_format", &self.config_format)
            .finish()
    }
}

impl<'a, T: Sized + Serialize> StoreBuilder<'a, T> {
    fn new(value: &'a T, path: impl AsRef<Path>) -> Self {
        Self {
            value,
            path: path.as_ref().to_path_buf(),
            pretty: true,
            overwrite: true,
            config_format: None,
        }
    }

    /// Toggle pretty-printing. Default: `true`. Formats without a pretty
    /// variant (xml/yaml) ignore this.
    pub const fn pretty(mut self, pretty: bool) -> Self {
        self.pretty = pretty;
        self
    }

    /// Toggle overwriting an existing file. Default: `true`. When `false`,
    /// [`execute`][StoreBuilder::execute] returns [`Error::FileExists`] if the
    /// file already exists.
    pub const fn overwrite(mut self, overwrite: bool) -> Self {
        self.overwrite = overwrite;
        self
    }

    /// Use a specific [`ConfigFormat`], overriding extension-based detection.
    pub const fn format(mut self, config_format: ConfigFormat) -> Self {
        self.config_format = Some(config_format);
        self
    }

    /// Store the value with the configured options.
    ///
    /// # Errors
    ///
    /// - Returns [`Error::UnsupportedFormat`] if the format can't be determined.
    /// - Returns [`Error::FileAccess`] if the file can't be written.
    /// - Returns [`Error::FileExists`] if `overwrite` is `false` and the file exists.
    /// - Returns `Error::<Format>` on serialization failure.
    pub fn execute(&self) -> Result<()> {
        let config_type = self
            .config_format
            .or_else(|| ConfigFormat::from_path(&self.path))
            .ok_or(Error::UnsupportedFormat)?;
        store_impl(
            self.value,
            &self.path,
            config_type,
            self.pretty,
            self.overwrite,
        )
    }
}
