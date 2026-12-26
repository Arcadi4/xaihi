//! XAIP v1: SQLite is only used during loading, never inside a simulation tick.
use crate::PackError;
#[cfg(feature = "lab")]
use crate::{PackSource, lab::validate_pack_id, toml_fixture::parse_json_program};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
#[cfg(feature = "lab")]
use xaihi_lab::Program;

pub struct XaipPackSource(Connection);

impl From<rusqlite::Error> for PackError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new(format!("XAIP: {error}"))
    }
}

#[derive(PartialEq, serde::Deserialize)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub stars: u8,
    pub element: String,
    pub profession: u32,
    pub weapon: u32,
    pub skills: String,
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct GearItem {
    pub id: String,
    pub name: String,
    pub weapon: Option<u32>,
    pub part: Option<u8>,
    pub level: Option<u32>,
    #[serde(default)]
    pub traits: String,
}

#[derive(serde::Deserialize)]
pub struct Roster {
    pub version: String,
    pub rank: u32,
    pub cards: Vec<Card>,
    pub gear: Vec<GearItem>,
}

pub enum View {
    Full,
    Compact,
    Overview,
    Combo,
    ComboCompact,
    /// Card.skills contains the original JSON skill array for structured export.
    Sheet,
}

impl XaipPackSource {
    pub fn open(path: &Path) -> Result<Self, PackError> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; BEGIN;")?;
        let app: i32 = db.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if app != i32::from_be_bytes(*b"XAIP") || version != 1 {
            return Err(PackError::new(format!(
                "invalid XAIP or unsupported schema {version}"
            )));
        }
        Ok(Self(db))
    }

    /// Optional catalog records in XAIP v1. These never modify the executable program.
    pub fn evidence(&self, key: &str) -> Result<String, PackError> {
        self.0.query_row(
            "SELECT payload FROM catalog WHERE kind='mechanics' AND id=?1",
            [key],
            |row| row.get(0),
        ).map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => PackError::new(format!(
                "no evidence for '{key}' in this snapshot (use summary or rebuild with import_ake.py)"
            )),
            _ => err.into(),
        })
    }

    fn equipment(&self) -> Result<Vec<GearItem>, PackError> {
        let mut query = self.0.prepare(
            "SELECT id, json_extract(payload,'$.name'), json_extract(payload,'$.data.weaponType'),
                    json_extract(payload,'$.data.partType'), json_extract(payload,'$.data.minWearLv'),
                    CASE WHEN kind='weapons' THEN
                      (SELECT group_concat(value,' / ') FROM json_each(payload,'$.data.weaponSkillList'))
                    ELSE
                      (SELECT group_concat(nullif(json_extract(value,'$.packAttrType'),''),' / ')
                       FROM json_each(payload,'$.data.displayAttrModifiers'))
                    END
             FROM catalog WHERE kind IN ('weapons','equipment')
             AND json_extract(payload,'$.name') IS NOT NULL
             AND NOT coalesce(json_extract(payload,'$.data.isStoryWeapon'),0)
             ORDER BY id"
        )?;
        let items = query.query_map([], |r| {
            Ok(GearItem {
                id: r.get(0)?,
                name: r.get(1)?,
                weapon: r.get(2)?,
                part: r.get(3)?,
                level: r.get(4)?,
                traits: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
            })
        })?;
        Ok(items.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn roster(&self, view: View) -> Result<Roster, PackError> {
        let (version, rank) = self
            .0
            .query_row("SELECT version,rank FROM manifest", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        let column = match view {
            View::Sheet => {
                "(SELECT json_extract(payload, '$.skills') FROM catalog WHERE kind='roster' AND catalog.id=roster.id)"
            }
            View::Full => "full_text",
            View::Compact => "compact",
            View::Overview => "overview",
            View::Combo => "combo",
            View::ComboCompact => "combo_compact",
        };
        let mut stmt = self.0.prepare(&format!(
            "SELECT id,name,stars,element,profession,weapon,{column} FROM roster ORDER BY rowid"
        ))?;
        let cards = stmt
            .query_map([], |r| {
                Ok(Card {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    stars: r.get(2)?,
                    element: r.get(3)?,
                    profession: r.get(4)?,
                    weapon: r.get(5)?,
                    skills: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Roster {
            version,
            rank,
            cards,
            gear: if matches!(view, View::Sheet) {
                self.equipment()?
            } else {
                Vec::new()
            },
        })
    }
}

#[cfg(feature = "lab")]
impl PackSource for XaipPackSource {
    fn available_pack_ids(&self) -> Result<Vec<String>, PackError> {
        let mut stmt = self.0.prepare("SELECT id FROM programs ORDER BY id")?;
        Ok(stmt
            .query_map([], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?)
    }

    fn load(&self, pack_id: &str) -> Result<Program, PackError> {
        validate_pack_id(pack_id)?;
        let payload: String = self
            .0
            .query_row("SELECT payload FROM programs WHERE id=?1", [pack_id], |r| {
                r.get(0)
            })
            .map_err(|e| PackError::new(format!("cannot load XAIP program '{pack_id}': {e}")))?;
        let program = parse_json_program(&payload)?;
        if program.pack_id != pack_id {
            return Err(PackError::new("XAIP program ID mismatch"));
        }
        Ok(program)
    }
}
