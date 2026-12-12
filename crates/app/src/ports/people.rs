//! People across the library: which face belongs to whom (ADR-0021), and
//! the names and merges the user gave them (ADR-0022).

use picturesque_core::people::{Assignment, FaceRect};
use picturesque_core::photo::PhotoId;

use super::catalog::{AnalyzerId, CatalogError};
use crate::library::PhotoQuery;

/// A person's id; stable until the library is regrouped, and for people
/// the user named or merged, also across regroups.
pub type PersonId = i64;

/// A photo whose faces have not been grouped at their current analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct UngroupedPhoto {
    pub photo: PhotoId,
    /// When the faces were analyzed; recorded with the grouping.
    pub stamp: String,
    /// Grouped before, at an older analysis.
    pub regrouped: bool,
    /// The faces analysis result.
    pub result: serde_json::Value,
}

/// A grouped face as stored, in the order it was grouped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersonFace {
    pub photo: PhotoId,
    pub face: u32,
    pub person: PersonId,
    /// A good view of the face: it shapes the person's centroid.
    pub seed: bool,
}

/// The grouping of one face, before new people have ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupedFace {
    pub face: u32,
    pub person: Assignment,
    pub seed: bool,
}

/// The grouping of one photo's faces at one analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupedPhoto {
    pub photo: PhotoId,
    pub stamp: String,
    pub faces: Vec<GroupedFace>,
}

/// A person among the photos of a filter.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonSummary {
    /// The person shown: never one merged into another.
    pub id: PersonId,
    pub name: Option<String>,
    /// Matching photos that show the person.
    pub photos: u32,
    /// The best of those photos (highest combined score, then lowest id).
    pub best_photo: PhotoId,
    /// The person's face in that photo (index in its faces result).
    pub best_face: u32,
}

/// A person as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonRecord {
    pub id: PersonId,
    pub name: Option<String>,
    /// The person this one was merged into: reads show that person.
    pub merged_into: Option<PersonId>,
}

/// A face the user tied to a person, by its box in the photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pin {
    pub photo: PhotoId,
    pub person: PersonId,
    pub rect: FaceRect,
}

/// The person shown for one grouped face of a photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoPerson {
    /// Index of the face in the photo's faces result.
    pub face: u32,
    /// The person shown: never one merged into another.
    pub person: PersonId,
    pub name: Option<String>,
    /// Photos of the library showing the person.
    pub photos: u32,
}

/// The seed faces of some people in one photo, with the faces analysis
/// they were grouped from.
#[derive(Debug, Clone, PartialEq)]
pub struct SeedFaces {
    pub photo: PhotoId,
    /// `(face, person)`, by face.
    pub faces: Vec<(u32, PersonId)>,
    pub result: serde_json::Value,
}

/// Storage of people.
pub trait PeopleStore: Send + Sync {
    /// Forgets every grouping when anything was grouped under a version
    /// other than `version`; returns whether it did. People the user named,
    /// pinned or merged are kept, with their pins.
    fn reset_people(&self, version: u32) -> Result<bool, CatalogError>;
    /// Up to `limit` photos analyzed by `faces` whose grouping is missing or
    /// older than their analysis, by photo id.
    fn ungrouped_photos(
        &self,
        faces: AnalyzerId,
        limit: usize,
    ) -> Result<Vec<UngroupedPhoto>, CatalogError>;
    /// Every grouped face, by photo and face.
    fn person_faces(&self) -> Result<Vec<PersonFace>, CatalogError>;
    /// The seed faces of `people`, by photo, only in photos grouped from
    /// their current `faces` analysis (a face index of an older analysis
    /// may point at another face now).
    fn seed_faces(
        &self,
        faces: AnalyzerId,
        people: &[PersonId],
    ) -> Result<Vec<SeedFaces>, CatalogError>;
    /// Replaces the grouping of `photos` in one transaction, giving ids to
    /// new people. Returns the ids of `Assignment::New(k)`, indexed by `k`.
    /// People left without faces are kept (ids are never reused) and not
    /// listed.
    fn record_people(
        &self,
        version: u32,
        photos: &[GroupedPhoto],
    ) -> Result<Vec<PersonId>, CatalogError>;
    /// People in the photos matching `filter` (all photos when `None`) with
    /// at least `min_photos` of them, most photos first.
    fn people(
        &self,
        filter: Option<&PhotoQuery>,
        min_photos: u32,
    ) -> Result<Vec<PersonSummary>, CatalogError>;
    /// The person shown for each grouped face of a photo, by face.
    fn photo_people(&self, photo: PhotoId) -> Result<Vec<PhotoPerson>, CatalogError>;
    /// One person, `None` when there is none with this id.
    fn person(&self, id: PersonId) -> Result<Option<PersonRecord>, CatalogError>;
    /// The people merged into `id`.
    fn merged_into(&self, id: PersonId) -> Result<Vec<PersonId>, CatalogError>;
    /// Names a person, or clears the name.
    fn set_person_name(&self, id: PersonId, name: Option<&str>) -> Result<(), CatalogError>;
    /// Merges `from` and the people merged into them into `into`, in one
    /// transaction; names `into` when `name` is given.
    fn merge_people(
        &self,
        into: PersonId,
        from: &[PersonId],
        name: Option<&str>,
    ) -> Result<(), CatalogError>;
    /// Undoes the merge of one person.
    fn unmerge_person(&self, id: PersonId) -> Result<(), CatalogError>;
    /// Every pin, by photo.
    fn pins(&self) -> Result<Vec<Pin>, CatalogError>;
    /// Adds pins; a pin on the same box of the same photo is replaced.
    fn add_pins(&self, pins: &[Pin]) -> Result<(), CatalogError>;
    /// Removes the pins of one person.
    fn remove_pins(&self, person: PersonId) -> Result<(), CatalogError>;
}
