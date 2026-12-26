use std::fmt;

pub mod branches;
pub mod relations;
pub mod xaip;

#[cfg(feature = "lab")]
mod lab;
#[cfg(feature = "lab")]
mod toml_fixture;
#[cfg(feature = "lab")]
pub use lab::{PackSource, TomlPackSource};
#[cfg(feature = "lab")]
pub use toml_fixture::{load_toml_fixture, parse_toml_program};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackError {
    pub message: String,
}

impl PackError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PackError {}
