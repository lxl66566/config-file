// Tests and helpers are format-gated; don't warn when a feature is disabled.
#![allow(unused)]

use std::{
    fs::File,
    path::{Path, PathBuf},
};

use config_file2::{ConfigFormat, LoadConfigFile, Storable, StoreConfigFile, error::Error};
use serde::{Deserialize, Serialize};
use tempfile::TempDir;

#[derive(Debug, Serialize, Deserialize, PartialEq, Default, Eq)]
struct TestConfig {
    host: String,
    port: u64,
    tags: Vec<String>,
    inner: TestConfigInner,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Default, Eq)]
struct TestConfigInner {
    answer: u8,
}

impl TestConfig {
    fn example() -> Self {
        Self {
            host: "example.com".to_string(),
            port: 443,
            tags: vec!["example".to_string(), "test".to_string()],
            inner: TestConfigInner { answer: 42 },
        }
    }
}

fn test_read_with_extension(extension: &str) {
    let config = TestConfig::load(format!("testdata/config.{extension}"));
    assert_eq!(config.unwrap().unwrap(), TestConfig::example());
}

fn test_write_with_extension(extension: &str) {
    let tempdir = TempDir::new().unwrap();
    let mut temp = tempdir.path().join("config");
    temp.set_extension(extension);
    TestConfig::example().store(&temp).unwrap();
    assert!(temp.is_file());
    assert_eq!(
        TestConfig::example(),
        TestConfig::load(&temp).unwrap().unwrap()
    );
}

// ---- ConfigFormat ----

#[test]
fn test_from_extension() {
    assert_eq!(ConfigFormat::from_extension(""), None);
    assert_eq!(ConfigFormat::from_extension("exe"), None);
    #[cfg(feature = "json")]
    assert_eq!(
        ConfigFormat::from_extension("JSON"),
        Some(ConfigFormat::Json)
    );
    #[cfg(feature = "yaml")]
    assert_eq!(
        ConfigFormat::from_extension("YML"),
        Some(ConfigFormat::Yaml)
    );
}

#[test]
fn test_format_display_from_str_roundtrip() {
    let formats: &[ConfigFormat] = &[
        #[cfg(feature = "json")]
        ConfigFormat::Json,
        #[cfg(feature = "json5")]
        ConfigFormat::Json5,
        #[cfg(feature = "toml")]
        ConfigFormat::Toml,
        #[cfg(feature = "xml")]
        ConfigFormat::Xml,
        #[cfg(feature = "yaml")]
        ConfigFormat::Yaml,
        #[cfg(feature = "ron")]
        ConfigFormat::Ron,
    ];
    for &format in formats {
        assert_eq!(format.to_string().parse::<ConfigFormat>(), Ok(format));
        // FromStr accepts any casing, like from_extension.
        assert_eq!(
            format.to_string().to_uppercase().parse::<ConfigFormat>(),
            Ok(format)
        );
    }
    let err = "nope".parse::<ConfigFormat>().unwrap_err();
    assert!(err.to_string().contains("nope"));
}

#[test]
#[cfg(feature = "yaml")]
fn test_yaml_extension_is_canonical() {
    assert_eq!(ConfigFormat::Yaml.extension(), "yaml");
}

// ---- load ----

#[test]
fn test_unknown() {
    let config = TestConfig::load("/tmp/foobar");
    assert!(matches!(config, Err(Error::UnsupportedFormat { .. })));
}

#[test]
fn test_unsupported_format_error_carries_path() {
    let err = TestConfig::load("/tmp/foobar").unwrap_err();
    match &err {
        Error::UnsupportedFormat { path } => assert_eq!(path, Path::new("/tmp/foobar")),
        _ => panic!("expected UnsupportedFormat, got {err:?}"),
    }
}

#[test]
#[cfg(feature = "toml")]
fn test_file_exists_error_carries_path() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("exists.toml");
    File::create(&temp).unwrap();
    let err = TestConfig::example()
        .store_opts(&temp)
        .overwrite(false)
        .execute()
        .unwrap_err();
    match &err {
        Error::FileExists { path } => assert_eq!(path, &temp),
        _ => panic!("expected FileExists, got {err:?}"),
    }
}

#[test]
#[cfg(feature = "toml")]
fn test_file_access_error_carries_path() {
    // A regular file as the parent directory: creating it must fail.
    let tempdir = TempDir::new().unwrap();
    let blocker = tempdir.path().join("blocker.toml");
    File::create(&blocker).unwrap();
    let target = blocker.join("config.toml");
    let err = TestConfig::example().store(&target).unwrap_err();
    match &err {
        Error::FileAccess { path, .. } => assert_eq!(path, &target),
        _ => panic!("expected FileAccess, got {err:?}"),
    }
}

#[test]
#[cfg(feature = "toml")]
fn test_file_not_found() {
    let config = TestConfig::load("/tmp/foobar.toml");
    assert!(config.unwrap().is_none());
}

#[test]
#[cfg(feature = "json")]
fn test_json() {
    test_read_with_extension("json");
    test_write_with_extension("json");
}

#[test]
#[cfg(feature = "json5")]
fn test_json5() {
    test_read_with_extension("json5");
    test_write_with_extension("json5");
}

#[test]
#[cfg(feature = "toml")]
fn test_toml() {
    test_read_with_extension("toml");
    test_write_with_extension("toml");
}

#[test]
#[cfg(feature = "xml")]
fn test_xml() {
    test_read_with_extension("xml");
    test_write_with_extension("xml");
}

#[test]
#[cfg(feature = "yaml")]
fn test_yaml() {
    test_read_with_extension("yml");
    test_write_with_extension("yaml");
}

#[test]
#[cfg(feature = "ron")]
fn test_ron() {
    test_read_with_extension("ron");
    test_write_with_extension("ron");
}

#[test]
#[cfg(feature = "toml")]
fn test_load_or_default() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("test_load_or_default.toml");
    assert_eq!(
        TestConfig::load_or_default(&temp).expect("load_or_default failed"),
        TestConfig::default()
    );
}

// ---- store ----

#[test]
#[cfg(all(feature = "toml", feature = "yaml"))]
fn test_store_load_with_format() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("test_store_load_with_format.toml");
    File::create(&temp).unwrap();
    TestConfig::example()
        .store_with_format(&temp, ConfigFormat::Yaml)
        .unwrap();
    assert!(TestConfig::load(&temp).is_err());
    assert!(TestConfig::load_with_format(&temp, ConfigFormat::Yaml).is_ok());
}

#[test]
#[cfg(feature = "toml")]
fn test_store_builder_round_trip() {
    let tempdir = TempDir::new().unwrap();
    for pretty in [true, false] {
        let temp = tempdir
            .path()
            .join(format!("test_store_builder_{pretty}.toml"));
        TestConfig::example()
            .store_opts(&temp)
            .pretty(pretty)
            .execute()
            .unwrap();
        assert_eq!(
            TestConfig::example(),
            TestConfig::load(&temp).unwrap().unwrap()
        );
    }
}

#[test]
#[cfg(feature = "toml")]
fn test_store_builder_pretty_compact_differ() {
    let tempdir = TempDir::new().unwrap();
    let pretty = tempdir.path().join("pretty.toml");
    let compact = tempdir.path().join("compact.toml");
    TestConfig::example()
        .store_opts(&pretty)
        .pretty(true)
        .execute()
        .unwrap();
    TestConfig::example()
        .store_opts(&compact)
        .pretty(false)
        .execute()
        .unwrap();
    // pretty TOML is multi-line and therefore larger than compact TOML.
    assert!(std::fs::metadata(&pretty).unwrap().len() > std::fs::metadata(&compact).unwrap().len());
}

#[test]
#[cfg(feature = "toml")]
fn test_store_builder_overwrite_false() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("test_store_builder_overwrite.toml");
    File::create(&temp).unwrap();
    assert!(
        TestConfig::example()
            .store_opts(&temp)
            .overwrite(false)
            .execute()
            .is_err()
    );
}

#[test]
#[cfg(feature = "toml")]
fn test_store_builder_format_override() {
    let tempdir = TempDir::new().unwrap();
    // an extension we don't recognize, but force toml via the builder.
    let temp = tempdir.path().join("test_store_builder_override.dat");
    TestConfig::example()
        .store_opts(&temp)
        .format(ConfigFormat::Toml)
        .execute()
        .unwrap();
    assert!(TestConfig::load(&temp).is_err());
    assert!(
        TestConfig::load_with_format(&temp, ConfigFormat::Toml)
            .unwrap()
            .is_some()
    );
}

// ---- atomic ----

/// A type that always fails to serialize, used to verify that a failed
/// atomic write never touches the existing target file.
struct AlwaysFail;
impl Serialize for AlwaysFail {
    fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error as _;
        Err(S::Error::custom("intentional serialization failure"))
    }
}

// Without the `atomic` feature, a serialization failure mid-write leaves the
// target file truncated/corrupt because it is opened (and truncated) before
// serialization. With `atomic`, the write goes to a temp file that is only
// renamed into place on success, so the original is guaranteed intact.
#[test]
#[cfg(all(feature = "atomic", feature = "toml"))]
fn test_atomic_preserves_original_on_serialize_failure() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("atomic_preserve_on_fail.toml");
    TestConfig::example().store(&temp).unwrap();
    let before = std::fs::read(&temp).unwrap();

    let res = AlwaysFail.store_opts(&temp).overwrite(true).execute();
    assert!(res.is_err(), "expected serialization to fail");

    assert_eq!(std::fs::read(&temp).unwrap(), before);
    // no leftover temp files in the directory
    assert_eq!(
        std::fs::read_dir(tempdir.path()).unwrap().count(),
        1,
        "temp file should be cleaned up"
    );
}

#[test]
#[cfg(all(feature = "atomic", feature = "toml"))]
fn test_atomic_overwrite_false_preserves_original() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("atomic_overwrite_false.toml");
    TestConfig::example().store(&temp).unwrap();
    let before = std::fs::read(&temp).unwrap();

    let res = TestConfig::default()
        .store_opts(&temp)
        .overwrite(false)
        .execute();
    assert!(res.is_err(), "expected FileExists error");

    assert_eq!(std::fs::read(&temp).unwrap(), before);
}

// ---- Storable ----

#[derive(Serialize)]
struct TestStorable {
    path: PathBuf,
}

impl Storable for TestStorable {
    fn path(&self) -> impl AsRef<Path> {
        &self.path
    }
}

#[test]
#[cfg(feature = "toml")]
fn test_save() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("test_save.toml");
    TestStorable { path: temp.clone() }.save().unwrap();
    assert!(temp.is_file());
}

#[test]
#[cfg(feature = "toml")]
fn test_save_opts() {
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("test_save_opts.toml");
    TestStorable { path: temp.clone() }
        .save_opts()
        .pretty(false)
        .execute()
        .unwrap();
    assert!(temp.is_file());
}

#[test]
#[cfg(feature = "toml")]
fn test_both_traits_no_ambiguity() {
    // Regression: importing both StoreConfigFile and Storable must not make
    // `.store(path)` / `.save()` ambiguous.
    let tempdir = TempDir::new().unwrap();
    let temp = tempdir.path().join("test_no_ambiguity.toml");
    let config = TestStorable { path: temp.clone() };
    config.store(&temp).unwrap(); // StoreConfigFile
    config.save().unwrap(); // Storable
    assert!(temp.is_file());
}
