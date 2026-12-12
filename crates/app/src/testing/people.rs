//! People kept in memory, over a [`MemoryCatalog`]'s faces analysis.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use picturesque_core::people::Assignment;
use picturesque_core::photo::PhotoId;

use super::MemoryCatalog;
use crate::library::PhotoQuery;
use crate::ports::catalog::{AnalyzerId, CatalogError, PhotoCatalog};
use crate::ports::people::{
    GroupedPhoto, PeopleStore, PersonFace, PersonId, PersonRecord, PersonSummary, PhotoPerson, Pin,
    SeedFaces, UngroupedPhoto,
};

#[derive(Debug, Default)]
struct State {
    /// (photo, face) → (person, seed).
    faces: BTreeMap<(PhotoId, u32), (PersonId, bool)>,
    /// Photo → (stamp, version).
    scans: HashMap<PhotoId, (String, u32)>,
    /// Person → (name, merged into).
    persons: BTreeMap<PersonId, (Option<String>, Option<PersonId>)>,
    pins: Vec<Pin>,
    next_id: PersonId,
}

impl State {
    /// The person shown for `id`.
    fn shown(&self, id: PersonId) -> PersonId {
        self.persons
            .get(&id)
            .and_then(|(_, into)| *into)
            .unwrap_or(id)
    }

    fn name(&self, id: PersonId) -> Option<String> {
        self.persons.get(&id).and_then(|(name, _)| name.clone())
    }

    /// Photos showing the person shown as `shown`.
    fn photos(&self, shown: PersonId) -> u32 {
        let mut photos: Vec<PhotoId> = self
            .faces
            .iter()
            .filter(|(_, (p, _))| self.shown(*p) == shown)
            .map(|((ph, _), _)| *ph)
            .collect();
        photos.dedup();
        photos.len() as u32
    }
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
        s.pins.retain(|p| p.photo != photo);
    }
}

impl PeopleStore for MemoryPeople {
    fn reset_people(&self, version: u32) -> Result<bool, CatalogError> {
        let mut s = self.state.lock().unwrap();
        let stale = s.scans.values().any(|(_, v)| *v != version);
        if stale {
            s.faces.clear();
            s.scans.clear();
            let pinned: Vec<PersonId> = s.pins.iter().map(|p| p.person).collect();
            let targets: Vec<PersonId> = s.persons.values().filter_map(|(_, i)| *i).collect();
            s.persons.retain(|id, (name, into)| {
                name.is_some() || into.is_some() || pinned.contains(id) || targets.contains(id)
            });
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

    fn seed_faces(
        &self,
        faces: AnalyzerId,
        people: &[PersonId],
    ) -> Result<Vec<SeedFaces>, CatalogError> {
        let results: HashMap<PhotoId, serde_json::Value> =
            self.catalog.analysis_results(faces)?.into_iter().collect();
        let s = self.state.lock().unwrap();
        let mut by_photo: BTreeMap<PhotoId, Vec<(u32, PersonId)>> = BTreeMap::new();
        for ((photo, face), (person, seed)) in &s.faces {
            if *seed && people.contains(person) {
                by_photo.entry(*photo).or_default().push((*face, *person));
            }
        }
        Ok(by_photo
            .into_iter()
            .filter_map(|(photo, faces)| {
                let result = results.get(&photo)?;
                // The stamp of an analysis is its result as text.
                let stamp = result.to_string();
                let current = s.scans.get(&photo)?.0 == stamp;
                current.then(|| SeedFaces {
                    photo,
                    faces,
                    result: result.clone(),
                })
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
                            let id = s.next_id;
                            created.push(id);
                            s.persons.insert(id, (None, None));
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
            let list = by_person.entry(s.shown(*person)).or_default();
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
                    name: s.name(id),
                    photos: photos.len() as u32,
                    best_photo,
                    best_face,
                })
            })
            .collect();
        people.sort_by(|a, b| b.photos.cmp(&a.photos).then(a.id.cmp(&b.id)));
        Ok(people)
    }

    fn photo_people(&self, photo: PhotoId) -> Result<Vec<PhotoPerson>, CatalogError> {
        let s = self.state.lock().unwrap();
        Ok(s.faces
            .range((photo, 0)..=(photo, u32::MAX))
            .map(|((_, face), (person, _))| {
                let shown = s.shown(*person);
                PhotoPerson {
                    face: *face,
                    person: shown,
                    name: s.name(shown),
                    photos: s.photos(shown),
                }
            })
            .collect())
    }

    fn person(&self, id: PersonId) -> Result<Option<PersonRecord>, CatalogError> {
        let s = self.state.lock().unwrap();
        Ok(s.persons.get(&id).map(|(name, into)| PersonRecord {
            id,
            name: name.clone(),
            merged_into: *into,
        }))
    }

    fn merged_into(&self, id: PersonId) -> Result<Vec<PersonId>, CatalogError> {
        let s = self.state.lock().unwrap();
        Ok(s.persons
            .iter()
            .filter(|(_, (_, into))| *into == Some(id))
            .map(|(p, _)| *p)
            .collect())
    }

    fn set_person_name(&self, id: PersonId, name: Option<&str>) -> Result<(), CatalogError> {
        let mut s = self.state.lock().unwrap();
        if let Some(person) = s.persons.get_mut(&id) {
            person.0 = name.map(str::to_owned);
        }
        Ok(())
    }

    fn merge_people(
        &self,
        into: PersonId,
        from: &[PersonId],
        name: Option<&str>,
    ) -> Result<(), CatalogError> {
        let mut s = self.state.lock().unwrap();
        for (id, person) in s.persons.iter_mut() {
            if from.contains(id) || person.1.is_some_and(|i| from.contains(&i)) {
                person.1 = Some(into);
            }
        }
        if let Some(name) = name
            && let Some(person) = s.persons.get_mut(&into)
        {
            person.0 = Some(name.to_owned());
        }
        Ok(())
    }

    fn unmerge_person(&self, id: PersonId) -> Result<(), CatalogError> {
        let mut s = self.state.lock().unwrap();
        if let Some(person) = s.persons.get_mut(&id) {
            person.1 = None;
        }
        Ok(())
    }

    fn pins(&self) -> Result<Vec<Pin>, CatalogError> {
        let mut pins = self.state.lock().unwrap().pins.clone();
        // As the catalog orders them: ties in matching go by pin order.
        pins.sort_by(|a, b| {
            (a.photo, a.person)
                .cmp(&(b.photo, b.person))
                .then(a.rect.x.total_cmp(&b.rect.x))
                .then(a.rect.y.total_cmp(&b.rect.y))
        });
        Ok(pins)
    }

    fn add_pins(&self, pins: &[Pin]) -> Result<(), CatalogError> {
        let mut s = self.state.lock().unwrap();
        for pin in pins {
            s.pins
                .retain(|p| !(p.photo == pin.photo && p.rect == pin.rect));
            s.pins.push(*pin);
        }
        Ok(())
    }

    fn remove_pins(&self, person: PersonId) -> Result<(), CatalogError> {
        self.state
            .lock()
            .unwrap()
            .pins
            .retain(|p| p.person != person);
        Ok(())
    }
}
