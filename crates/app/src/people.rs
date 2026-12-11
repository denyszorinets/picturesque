//! People across the library (ADR-0021): after faces are analyzed, each
//! new face is grouped with the person it looks like, in the background.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use picturesque_core::people::{PEOPLE_REVISION, People, qualify};
use picturesque_core::photo::PhotoId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::analysis::faces::{FaceAnalyzer, faces, signatures};
use crate::library::PhotoQuery;
use crate::ports::catalog::{CatalogError, PhotoCatalog};
use crate::ports::people::{GroupedFace, GroupedPhoto, PeopleStore, UngroupedPhoto};
use crate::series::{DEBOUNCE, MAX_WAIT, settle};

/// Version of the grouping: the faces analyzer and the grouping rules. A
/// change regroups the library.
pub const PEOPLE_VERSION: u32 = FaceAnalyzer::ID.version * 100 + PEOPLE_REVISION;
/// Photos grouped per transaction; stopping waits for at most one, or for
/// a load of the people (every faces result of the library).
const CHUNK: usize = 500;
/// A person is listed from this many matching photos on.
const MIN_PHOTOS: u32 = 2;

/// Arguments of `people`.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct PeopleArgs {
    /// People in the photos matching this filter; all photos when absent.
    /// A `person` in the filter is kept: then only the people seen with
    /// that person are listed.
    #[ts(optional)]
    pub filter: Option<PhotoQuery>,
}

/// A person, as `people` lists them.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PersonView {
    #[ts(type = "number")]
    pub id: i64,
    /// Matching photos that show the person.
    pub photos: u32,
    /// The best of those photos.
    #[ts(type = "number")]
    pub best_photo_id: i64,
    /// The person's face in that photo: left, top, width and height as
    /// fractions of the photo.
    pub face: Option<FaceBox>,
}

/// Where a face is, as fractions of the photo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FaceBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The person of one face of a photo (`get_photo`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FacePerson {
    /// Index of the face in the photo's `faces`.
    pub face: u32,
    #[ts(type = "number")]
    pub person_id: i64,
    /// Photos in the library showing the person.
    pub photos: u32,
}

/// Groups faces into people and answers questions about them.
pub struct PeopleService {
    store: Arc<dyn PeopleStore>,
    catalog: Arc<dyn PhotoCatalog>,
    /// The people as last grouped; `None` until loaded. Also serializes
    /// grouping runs.
    people: Mutex<Option<People>>,
    stopping: AtomicBool,
    notify: Mutex<Option<Sender<()>>>,
}

impl std::fmt::Debug for PeopleService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PeopleService").finish_non_exhaustive()
    }
}

impl PeopleService {
    pub fn new(store: Arc<dyn PeopleStore>, catalog: Arc<dyn PhotoCatalog>) -> Self {
        Self {
            store,
            catalog,
            people: Mutex::new(None),
            stopping: AtomicBool::new(false),
            notify: Mutex::new(None),
        }
    }

    /// Groups every face not grouped yet. Returns the number of photos
    /// grouped; stops early, between chunks, when asked to.
    pub fn regroup(&self) -> Result<usize, CatalogError> {
        let mut cached = self.people.lock().expect("people lock");
        if self.store.reset_people(PEOPLE_VERSION)? {
            *cached = None;
        }
        let result = self.regroup_with(&mut cached);
        if result.is_err() {
            // New people may lack ids: load again next time.
            *cached = None;
        }
        result
    }

    fn regroup_with(&self, cached: &mut Option<People>) -> Result<usize, CatalogError> {
        let mut grouped = 0;
        while !self.stopping.load(Ordering::Relaxed) {
            let batch = self.store.ungrouped_photos(FaceAnalyzer::ID, CHUNK)?;
            if batch.is_empty() {
                break;
            }
            // A photo analyzed again leaves the people its old faces shaped:
            // load them without it, as a restart would.
            let again: HashSet<PhotoId> = batch
                .iter()
                .filter(|u| u.regrouped)
                .map(|u| u.photo)
                .collect();
            if !again.is_empty() {
                *cached = None;
            }
            let people = match cached {
                Some(people) => people,
                None => cached.insert(self.load(&again)?),
            };
            let photos: Vec<GroupedPhoto> = batch.iter().map(|u| group(people, u)).collect();
            let ids = self.store.record_people(PEOPLE_VERSION, &photos)?;
            people.confirm(&ids);
            grouped += batch.len();
        }
        Ok(grouped)
    }

    /// The people grouped so far, from their seed faces outside `without`.
    fn load(&self, without: &HashSet<PhotoId>) -> Result<People, CatalogError> {
        let mut stored = self.store.person_faces()?;
        stored.retain(|f| !without.contains(&f.photo));
        if stored.is_empty() {
            return Ok(People::default());
        }
        let results: HashMap<PhotoId, Vec<Option<Vec<f32>>>> = self
            .catalog
            .analysis_results(FaceAnalyzer::ID)?
            .into_iter()
            .map(|(id, result)| (id, signatures(&result)))
            .collect();
        let members = stored.iter().filter(|f| f.seed).filter_map(|f| {
            let signature = results.get(&f.photo)?.get(f.face as usize)?.as_deref()?;
            Some((f.person, signature))
        });
        Ok(People::from_members(members))
    }

    /// People in the photos matching `args.filter`, with their best photo
    /// and face there.
    pub fn people(&self, args: &PeopleArgs) -> Result<Vec<PersonView>, CatalogError> {
        let listed = self.store.people(args.filter.as_ref(), MIN_PHOTOS)?;
        let mut views = Vec::with_capacity(listed.len());
        for person in listed {
            let face = self
                .catalog
                .analysis(person.best_photo)?
                .into_iter()
                .find(|(name, version, _)| {
                    *name == FaceAnalyzer::ID.name && *version == FaceAnalyzer::ID.version
                })
                .and_then(|(_, _, result)| faces(&result))
                .and_then(|f| f.get(person.best_face as usize).copied())
                .map(|f| FaceBox {
                    x: f.x,
                    y: f.y,
                    width: f.width,
                    height: f.height,
                });
            views.push(PersonView {
                id: person.id,
                photos: person.photos,
                best_photo_id: person.best_photo.0,
                face,
            });
        }
        Ok(views)
    }

    /// The person of each grouped face of a photo.
    pub fn photo_people(&self, id: PhotoId) -> Result<Vec<FacePerson>, CatalogError> {
        Ok(self
            .store
            .photo_people(id)?
            .into_iter()
            .map(|(face, person_id, photos)| FacePerson {
                face,
                person_id,
                photos,
            })
            .collect())
    }

    /// Asks the background worker to group new faces.
    pub fn notify(&self) {
        if let Some(tx) = self.notify.lock().expect("notify lock").as_ref() {
            let _ = tx.send(());
        }
    }

    /// Stops the background worker after its current chunk.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::Relaxed);
        *self.notify.lock().expect("notify lock") = None;
    }

    /// Groups once now and then whenever notified.
    pub fn start(self: &Arc<Self>) {
        self.stopping.store(false, Ordering::Relaxed);
        let (tx, rx) = channel();
        *self.notify.lock().expect("notify lock") = Some(tx);
        let service = Arc::clone(self);
        std::thread::spawn(move || {
            let _ = service.regroup();
            worker(&service, &rx);
        });
    }
}

fn worker(service: &PeopleService, rx: &Receiver<()>) {
    while rx.recv().is_ok() {
        if !settle(rx, DEBOUNCE, MAX_WAIT) {
            return;
        }
        let _ = service.regroup();
    }
}

/// The people of one photo's faces, in face order.
fn group(people: &mut People, photo: &UngroupedPhoto) -> GroupedPhoto {
    let views = faces(&photo.result).unwrap_or_default();
    let signatures = signatures(&photo.result);
    let faces = views
        .iter()
        .zip(&signatures)
        .enumerate()
        .filter_map(|(i, (view, signature))| {
            let grade = qualify(view.width.max(view.height), view.score, view.yaw);
            let person = people.assign(signature.as_deref()?, grade)?;
            Some(GroupedFace {
                face: i as u32,
                person,
                seed: grade == picturesque_core::people::Grade::Seed,
            })
        })
        .collect();
    GroupedPhoto {
        photo: photo.photo,
        stamp: photo.stamp.clone(),
        faces,
    }
}

#[cfg(test)]
mod tests;
