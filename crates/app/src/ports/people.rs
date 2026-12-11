//! People across the library: which face belongs to whom (ADR-0021).

use picturesque_core::people::Assignment;
use picturesque_core::photo::PhotoId;

use super::catalog::{AnalyzerId, CatalogError};
use crate::library::PhotoQuery;

/// A person's id; stable until the library is regrouped.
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
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonSummary {
    pub id: PersonId,
    /// Matching photos that show the person.
    pub photos: u32,
    /// The best of those photos (highest combined score, then lowest id).
    pub best_photo: PhotoId,
    /// The person's face in that photo (index in its faces result).
    pub best_face: u32,
}

/// Storage of people.
pub trait PeopleStore: Send + Sync {
    /// Forgets every person when anything was grouped under a version other
    /// than `version`; returns whether it did.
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
    /// The person of each grouped face of a photo, with the person's number
    /// of photos in the library: `(face, person, photos)`.
    fn photo_people(&self, photo: PhotoId) -> Result<Vec<(u32, PersonId, u32)>, CatalogError>;
}
