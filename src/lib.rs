#![doc = include_str!("../README.md")]

pub mod error;
pub mod format;
pub mod load;
pub mod store;

pub use error::Result;
pub use format::ConfigFormat;
pub use load::LoadConfigFile;
pub use store::{Storable, StoreBuilder, StoreConfigFile};
