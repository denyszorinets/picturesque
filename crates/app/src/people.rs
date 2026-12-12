//! People across the library (ADR-0021): after faces are analyzed, each
//! new face is grouped with the person it looks like, in the background.
//! Faces the user tied to a person by naming or merging (ADR-0022) stay
//! with that person, also when the library is regrouped.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use picturesque_core::people::{
    Assignment, FaceRect, Grade, PEOPLE_REVISION, People, match_pins, qualify,
};
use picturesque_core::photo::PhotoId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::analysis::faces::{FaceAnalyzer, FaceView, faces, signatures};
use crate::library::PhotoQuery;
use crate::ports::catalog::{CatalogError, PhotoCatalog};
use crate::ports::people::{GroupedFace, GroupedPhoto, PeopleStore, PersonId, Pin, UngroupedPhoto};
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
    pub name: Option<String>,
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
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FacePerson {
    /// Index of the face in the photo's `faces`.
    pub face: u32,
    #[ts(type = "number")]
    pub person_id: i64,
    pub name: Option<String>,
    /// Photos in the library showing the person.
    pub photos: u32,
}

/// Groups faces into people and answers questions about them.
pub struct PeopleService {
    store: Arc<dyn PeopleStore>,
    catalog: Arc<dyn PhotoCatalog>,
    /// The people as last grouped, with the pins; `None` until loaded.
    /// Also serializes grouping runs.
    people: Mutex<Option<Grouping>>,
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

    fn regroup_with(&self, cached: &mut Option<Grouping>) -> Result<usize, CatalogError> {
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
            // A pinned photo whose analysis arrived after the load (as after a
            // new faces analyzer) holds faces the centroids lack.
            let unresolved = cached.as_ref().is_some_and(|g| {
                batch
                    .iter()
                    .any(|u| g.pins.contains_key(&u.photo) && !g.resolved.contains(&u.photo))
            });
            if !again.is_empty() || unresolved {
                *cached = None;
            }
            let grouping = match cached {
                Some(grouping) => grouping,
                None => cached.insert(self.load(&again)?),
            };
            let photos: Vec<GroupedPhoto> = batch.iter().map(|u| grouping.group(u)).collect();
            let ids = self.store.record_people(PEOPLE_VERSION, &photos)?;
            grouping.people.confirm(&ids);
            grouped += batch.len();
        }
        Ok(grouped)
    }

    /// The people grouped so far, from their seed faces outside `without`
    /// and the faces pinned to them, in photo and face order, as they were
    /// grouped.
    fn load(&self, without: &HashSet<PhotoId>) -> Result<Grouping, CatalogError> {
        let mut pins: HashMap<PhotoId, Vec<Pin>> = HashMap::new();
        for pin in self.store.pins()? {
            pins.entry(pin.photo).or_default().push(pin);
        }
        let mut stored = self.store.person_faces()?;
        stored.retain(|f| f.seed && !without.contains(&f.photo));
        if stored.is_empty() && pins.is_empty() {
            return Ok(Grouping::default());
        }
        let results = self.catalog.analysis_results(FaceAnalyzer::ID)?;
        let results: HashMap<PhotoId, &serde_json::Value> =
            results.iter().map(|(id, r)| (*id, r)).collect();
        // (photo, face) → person; a pin wins over the stored grouping.
        let mut members: BTreeMap<(PhotoId, u32), PersonId> = stored
            .iter()
            .map(|f| ((f.photo, f.face), f.person))
            .collect();
        let mut resolved = HashSet::new();
        for (photo, photo_pins) in &pins {
            if let Some(result) = results.get(photo) {
                resolved.insert(*photo);
                for (face, person) in pinned(photo_pins, &faces(result).unwrap_or_default()) {
                    members.insert((*photo, face), person);
                }
            }
        }
        let signatures: HashMap<PhotoId, Vec<Option<Vec<f32>>>> = members
            .keys()
            .map(|(photo, _)| *photo)
            .collect::<HashSet<_>>()
            .into_iter()
            .filter_map(|photo| Some((photo, signatures(results.get(&photo)?))))
            .collect();
        let members = members.iter().filter_map(|((photo, face), person)| {
            let signature = signatures.get(photo)?.get(*face as usize)?.as_deref()?;
            Some((*person, signature))
        });
        Ok(Grouping {
            people: People::from_members(members),
            pins,
            resolved,
        })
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
                name: person.name,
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
            .map(|p| FacePerson {
                face: p.face,
                person_id: p.person,
                name: p.name,
                photos: p.photos,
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

/// The people grouped so far and the faces the user pinned to them.
#[derive(Debug, Default)]
struct Grouping {
    people: People,
    pins: HashMap<PhotoId, Vec<Pin>>,
    /// Photos whose pins were matched to their faces at the load.
    resolved: HashSet<PhotoId>,
}

impl Grouping {
    /// The people of one photo's faces, in face order. A pinned face goes
    /// to its person as it is: it is already in the person's centroid.
    fn group(&mut self, photo: &UngroupedPhoto) -> GroupedPhoto {
        let views = faces(&photo.result).unwrap_or_default();
        let signatures = signatures(&photo.result);
        let pinned: HashMap<u32, PersonId> = self
            .pins
            .get(&photo.photo)
            .map(|pins| pinned(pins, &views).collect())
            .unwrap_or_default();
        let faces = views
            .iter()
            .enumerate()
            .filter_map(|(i, view)| {
                let i = i as u32;
                if let Some(person) = pinned.get(&i) {
                    return Some(GroupedFace {
                        face: i,
                        person: Assignment::Existing(*person),
                        seed: true,
                    });
                }
                let signature = signatures.get(i as usize)?.as_deref()?;
                let grade = qualify(view.width.max(view.height), view.score, view.yaw);
                let person = self.people.assign(signature, grade)?;
                Some(GroupedFace {
                    face: i,
                    person,
                    seed: grade == Grade::Seed,
                })
            })
            .collect();
        GroupedPhoto {
            photo: photo.photo,
            stamp: photo.stamp.clone(),
            faces,
        }
    }
}

/// The face box of an analyzed face.
fn rect(face: &FaceView) -> FaceRect {
    FaceRect {
        x: face.x,
        y: face.y,
        width: face.width,
        height: face.height,
    }
}

/// The faces of one photo that its pins hold: `(face, person)`.
fn pinned<'a>(pins: &'a [Pin], faces: &[FaceView]) -> impl Iterator<Item = (u32, PersonId)> + 'a {
    let rects: Vec<FaceRect> = faces.iter().map(rect).collect();
    let pin_rects: Vec<FaceRect> = pins.iter().map(|p| p.rect).collect();
    match_pins(&pin_rects, &rects)
        .into_iter()
        .zip(pins)
        .filter_map(|(face, pin)| Some((face? as u32, pin.person)))
}

mod decisions;
pub use decisions::{MergePeopleArgs, PeopleError, RenamePersonArgs, UnmergePersonArgs};

#[cfg(test)]
mod tests;
