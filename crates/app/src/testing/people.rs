//! People kept in memory, over a [`MemoryCatalog`]'s faces analysis.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use picturesque_core::people::Assignment;
use picturesque_core::photo::PhotoId;

use super::MemoryCatalog;
use crate::library::PhotoQuery;
use crate::ports::catalog::{AnalyzerId, CatalogError, PhotoCatalog};
use crate::ports::people::{
    GroupedPhoto, PeopleStore, PersonFace, PersonId, PersonSummary, UngroupedPhoto,
};

#[derive(Debug, Default)]
struct State {
    /// (photo, face) → (person, seed).
    faces: BTreeMap<(PhotoId, u32), (PersonId, bool)>,
    /// Photo → (stamp, version).
    scans: HashMap<PhotoId, (String, u32)>,
    next_id: PersonId,
}

/// People in memory. The stamp of an analysis is its result as text, so a
/// changed result counts as a new analysis.
pub struct MemoryPeople {
    catalog: Arc<MemoryCatalog>,
    state: Mutex<State>,
}

impl std::fmt::Debug for MemoryPeople {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryPeople").finish_non_exhaustive()
    }
}

impl MemoryPeople {
    pub fn new(catalog: Arc<MemoryCatalog>) -> Self {
        Self {
            catalog,
            state: Mutex::new(State {
                next_id: 1,
                ..State::default()
            }),
        }
    }
}

impl MemoryPeople {
    /// Forgets a deleted photo, as the catalog's cascade does.
    pub fn forget_photo(&self, photo: PhotoId) {
        let mut s = self.state.lock().unwrap();
        s.faces.retain(|(p, _), _| *p != photo);
        s.scans.remove(&photo);
    }
}

impl PeopleStore for MemoryPeople {
    fn reset_people(&self, version: u32) -> Result<bool, CatalogError> {
        let mut s = self.state.lock().unwrap();
        let stale = s.scans.values().any(|(_, v)| *v != version);
        if stale {
            s.faces.clear();
            s.scans.clear();
        }
        Ok(stale)
    }

    fn ungrouped_photos(
        &self,
        faces: AnalyzerId,
        limit: usize,
    ) -> Result<Vec<UngroupedPhoto>, CatalogError> {
        let mut results = self.catalog.analysis_results(faces)?;
        results.sort_by_key(|(id, _)| *id);
        let s = self.state.lock().unwrap();
        Ok(results
            .into_iter()
            .map(|(photo, result)| UngroupedPhoto {
                photo,
                stamp: result.to_string(),
                regrouped: s.scans.contains_key(&photo),
                result,
            })
            .filter(|u| {
                s.scans
                    .get(&u.photo)
                    .is_none_or(|(stamp, _)| *stamp != u.stamp)
            })
            .take(limit)
            .collect())
    }

    fn person_faces(&self) -> Result<Vec<PersonFace>, CatalogError> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .faces
            .iter()
            .map(|((photo, face), (person, seed))| PersonFace {
                photo: *photo,
                face: *face,
                person: *person,
                seed: *seed,
            })
            .collect())
    }

    fn record_people(
        &self,
        version: u32,
        photos: &[GroupedPhoto],
    ) -> Result<Vec<PersonId>, CatalogError> {
        let mut s = self.state.lock().unwrap();
        let mut created = Vec::new();
        for photo in photos {
            s.faces.retain(|(p, _), _| *p != photo.photo);
            for face in &photo.faces {
                let person = match face.person {
                    Assignment::Existing(id) => id,
                    Assignment::New(k) => {
                        while created.len() <= k {
                            created.push(s.next_id);
                            s.next_id += 1;
                        }
                        created[k]
                    }
                };
                s.faces
                    .insert((photo.photo, face.face), (person, face.seed));
            }
            s.scans.insert(photo.photo, (photo.stamp.clone(), version));
        }
        Ok(created)
    }

    fn people(
        &self,
        filter: Option<&PhotoQuery>,
        min_photos: u32,
    ) -> Result<Vec<PersonSummary>, CatalogError> {
        // Only the `photo_ids` filter is honoured here.
        let allowed = filter.and_then(|f| f.photo_ids.clone());
        let scores = self.catalog.scores.lock().unwrap().clone();
        let s = self.state.lock().unwrap();
        let mut by_person: BTreeMap<PersonId, Vec<(PhotoId, u32)>> = BTreeMap::new();
        for ((photo, face), (person, _)) in &s.faces {
            if allowed.as_ref().is_some_and(|ids| !ids.contains(&photo.0)) {
                continue;
            }
            let list = by_person.entry(*person).or_default();
            if !list.iter().any(|(p, _)| p == photo) {
                list.push((*photo, *face));
            }
        }
        let score = |p: &PhotoId| scores.get(p).map(|s| s.score);
        let mut people: Vec<PersonSummary> = by_person
            .into_iter()
            .filter(|(_, photos)| photos.len() as u32 >= min_photos)
            .filter_map(|(id, photos)| {
                let (best_photo, best_face) = *photos.iter().min_by(|a, b| {
                    score(&b.0)
                        .partial_cmp(&score(&a.0))
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(a.0.cmp(&b.0))
                })?;
                Some(PersonSummary {
                    id,
                    photos: photos.len() as u32,
                    best_photo,
                    best_face,
                })
            })
            .collect();
        people.sort_by(|a, b| b.photos.cmp(&a.photos).then(a.id.cmp(&b.id)));
        Ok(people)
    }

    fn photo_people(&self, photo: PhotoId) -> Result<Vec<(u32, PersonId, u32)>, CatalogError> {
        let s = self.state.lock().unwrap();
        let count = |person: PersonId| {
            let mut photos: Vec<PhotoId> = s
                .faces
                .iter()
                .filter(|(_, (p, _))| *p == person)
                .map(|((ph, _), _)| *ph)
                .collect();
            photos.dedup();
            photos.len() as u32
        };
        Ok(s.faces
            .range((photo, 0)..=(photo, u32::MAX))
            .map(|((_, face), (person, _))| (*face, *person, count(*person)))
            .collect())
    }
}
