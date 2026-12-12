//! The user's decisions about people (ADR-0022): names and merges. Both pin
//! the seed faces of the people involved, so the decisions survive a
//! regroup of the library.

use std::collections::BTreeMap;
use std::fmt;

use picturesque_core::photo::PhotoId;
use serde::Deserialize;
use ts_rs::TS;

use super::{PeopleService, rect};
use crate::analysis::faces::{FaceAnalyzer, faces};
use crate::ports::catalog::CatalogError;
use crate::ports::people::{PersonId, PersonRecord, Pin};

/// A name is at most this many characters.
pub const MAX_NAME: usize = 100;

/// Arguments of `rename_person`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RenamePersonArgs {
    #[ts(type = "number")]
    pub id: i64,
    /// The new name; `null` or blank clears it.
    #[serde(default)]
    pub name: Option<String>,
}

/// Arguments of `merge_people`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct MergePeopleArgs {
    /// The person kept.
    #[ts(type = "number")]
    pub into: i64,
    /// The people shown as `into` from now on.
    #[ts(type = "number[]")]
    pub from: Vec<i64>,
}

/// Arguments of `unmerge_person`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UnmergePersonArgs {
    /// A person merged into another, shown on its own again.
    #[ts(type = "number")]
    pub id: i64,
}

/// Why a decision about people was refused or failed.
#[derive(Debug)]
pub enum PeopleError {
    NotFound(String),
    Invalid(String),
    Catalog(CatalogError),
}

impl fmt::Display for PeopleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(m) | Self::Invalid(m) => f.write_str(m),
            Self::Catalog(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for PeopleError {}

impl From<CatalogError> for PeopleError {
    fn from(e: CatalogError) -> Self {
        Self::Catalog(e)
    }
}

impl PeopleService {
    /// Names a person (the one it was merged into, for a merged person) or
    /// clears the name. Naming pins the person's seed faces.
    pub fn rename(&self, args: &RenamePersonArgs) -> Result<(), PeopleError> {
        let name = clean_name(args.name.as_deref())?;
        let shown = self.shown(args.id)?;
        let group = self.group_of(shown.id)?;
        self.store.set_person_name(shown.id, name.as_deref())?;
        if name.is_some() {
            self.pin_seeds(&group)?;
        } else if group.len() == 1 {
            // Pins of merged people keep the merge; only an unmerged,
            // unnamed person loses them.
            self.store.remove_pins(shown.id)?;
        }
        Ok(())
    }

    /// Shows the people of `from` as `into` from now on. `into` keeps its
    /// name, or takes the first name among `from`.
    pub fn merge(&self, args: &MergePeopleArgs) -> Result<(), PeopleError> {
        let into = self.record(args.into)?;
        if let Some(other) = into.merged_into {
            return Err(PeopleError::Invalid(format!(
                "Person {} is merged into person {other}; merge into that one.",
                into.id
            )));
        }
        let mut from: Vec<PersonRecord> = Vec::new();
        for id in &args.from {
            let shown = self.shown(*id)?;
            if shown.id != into.id && !from.iter().any(|f| f.id == shown.id) {
                from.push(shown);
            }
        }
        if from.is_empty() {
            return Err(PeopleError::Invalid(
                "`from` must name another person than `into`.".into(),
            ));
        }
        let mut group = self.group_of(into.id)?;
        for f in &from {
            group.extend(self.group_of(f.id)?);
        }
        self.pin_seeds(&group)?;
        let name = match into.name {
            Some(_) => None,
            None => from.iter().find_map(|f| f.name.clone()),
        };
        let ids: Vec<PersonId> = from.iter().map(|f| f.id).collect();
        self.store.merge_people(into.id, &ids, name.as_deref())?;
        Ok(())
    }

    /// Shows a merged person on its own again.
    pub fn unmerge(&self, args: &UnmergePersonArgs) -> Result<(), PeopleError> {
        let person = self.record(args.id)?;
        if person.merged_into.is_none() {
            return Err(PeopleError::Invalid(format!(
                "Person {} is not merged into anyone.",
                person.id
            )));
        }
        self.store.unmerge_person(person.id)?;
        Ok(())
    }

    fn record(&self, id: PersonId) -> Result<PersonRecord, PeopleError> {
        self.store
            .person(id)?
            .ok_or_else(|| PeopleError::NotFound(format!("There is no person {id}.")))
    }

    /// The person shown for `id`: itself, or the one it was merged into.
    fn shown(&self, id: PersonId) -> Result<PersonRecord, PeopleError> {
        let person = self.record(id)?;
        match person.merged_into {
            Some(into) => self.record(into),
            None => Ok(person),
        }
    }

    /// A shown person and the people merged into it.
    fn group_of(&self, id: PersonId) -> Result<Vec<PersonId>, CatalogError> {
        let mut group = vec![id];
        group.extend(self.store.merged_into(id)?);
        Ok(group)
    }

    /// Pins the seed faces of `people`, each to its own person.
    fn pin_seeds(&self, people: &[PersonId]) -> Result<(), CatalogError> {
        let mut by_photo: BTreeMap<PhotoId, Vec<(u32, PersonId)>> = BTreeMap::new();
        for face in self.store.person_faces()? {
            if face.seed && people.contains(&face.person) {
                by_photo
                    .entry(face.photo)
                    .or_default()
                    .push((face.face, face.person));
            }
        }
        let mut pins = Vec::new();
        for (photo, seeds) in by_photo {
            let views = self
                .catalog
                .analysis(photo)?
                .into_iter()
                .find(|(name, version, _)| {
                    *name == FaceAnalyzer::ID.name && *version == FaceAnalyzer::ID.version
                })
                .and_then(|(_, _, result)| faces(&result))
                .unwrap_or_default();
            for (face, person) in seeds {
                if let Some(view) = views.get(face as usize) {
                    pins.push(Pin {
                        photo,
                        person,
                        rect: rect(view),
                    });
                }
            }
        }
        self.store.add_pins(&pins)
    }
}

/// The name trimmed, `None` when blank; refused when too long.
fn clean_name(name: Option<&str>) -> Result<Option<String>, PeopleError> {
    let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) else {
        return Ok(None);
    };
    if name.chars().count() > MAX_NAME {
        return Err(PeopleError::Invalid(format!(
            "A name has at most {MAX_NAME} characters."
        )));
    }
    Ok(Some(name.to_owned()))
}

#[cfg(test)]
mod tests;
