use crate::{PackError, load_toml_fixture};
use std::{
    fs,
    path::{Path, PathBuf},
};
use xaihi_lab::Program;

/// All sources use the same validated program representation.
pub trait PackSource {
    fn available_pack_ids(&self) -> Result<Vec<String>, PackError> {
        Err(PackError::new("this pack source does not support listing"))
    }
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
    fn available_pack_ids(&self) -> Result<Vec<String>, PackError> {
        self.available_pack_ids()
    }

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

pub(crate) fn validate_pack_id(pack_id: &str) -> Result<(), PackError> {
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
