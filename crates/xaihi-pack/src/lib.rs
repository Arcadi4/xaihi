use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use xaihi_core::Program;

mod toml_fixture;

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

/// Local pack loading boundary. The v1 development implementation is a TOML
/// fixture store; the future compiled pack format can implement this trait
/// without changing the simulator.
pub trait PackSource {
    fn load(&self, pack_id: &str) -> Result<Program, PackError>;
}

/// Development-only local store: `<root>/<pack-id>.toml`.
#[derive(Clone, Debug)]
pub struct TomlPackSource {
    root: PathBuf,
}

impl TomlPackSource {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn pack_path(&self, pack_id: &str) -> Result<PathBuf, PackError> {
        validate_pack_id(pack_id)?;
        Ok(self.root.join(format!("{pack_id}.toml")))
    }

    pub fn available_pack_ids(&self) -> Result<Vec<String>, PackError> {
        let entries = fs::read_dir(&self.root).map_err(|error| {
            PackError::new(format!(
                "cannot read pack directory {}: {error}",
                self.root.display()
            ))
        })?;
        let mut ids = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| {
                PackError::new(format!(
                    "cannot read pack directory {}: {error}",
                    self.root.display()
                ))
            })?;
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("toml") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            if validate_pack_id(stem).is_ok() {
                ids.push(stem.to_string());
            }
        }
        ids.sort();
        Ok(ids)
    }
}

impl PackSource for TomlPackSource {
    fn load(&self, pack_id: &str) -> Result<Program, PackError> {
        let path = self.pack_path(pack_id)?;
        let program = load_toml_fixture(&path)?;
        if program.pack_id != pack_id {
            return Err(PackError::new(format!(
                "pack file {} declares pack id '{}', expected '{}'",
                path.display(),
                program.pack_id,
                pack_id
            )));
        }
        Ok(program)
    }
}

fn validate_pack_id(pack_id: &str) -> Result<(), PackError> {
    if pack_id.is_empty()
        || pack_id.contains('/')
        || pack_id.contains('\\')
        || pack_id.contains("..")
    {
        return Err(PackError::new(format!(
            "invalid pack id '{pack_id}' for the local pack store"
        )));
    }
    Ok(())
}
