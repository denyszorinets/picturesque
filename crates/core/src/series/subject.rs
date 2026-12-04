//! What a photo is mainly of; decides whether it has a pose level.

/// The main subject of a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Subject {
    Person,
    Animal,
    Other,
}

impl Subject {
    /// People and animals have poses; everything else does not.
    pub fn has_pose(self) -> bool {
        self != Self::Other
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Animal => "animal",
            Self::Other => "other",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "person" => Some(Self::Person),
            "animal" => Some(Self::Animal),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

/// A person box must cover this share of the frame to count.
pub const MIN_PERSON_AREA: f32 = 0.05;
/// A face this many pixels tall or wider makes the photo a person's.
pub const MIN_PERSON_FACE_PX: u32 = 40;
/// The summed animal share of the zero-shot prompts that makes an animal.
pub const MIN_ANIMAL_SHARE: f32 = 0.5;

/// Signals about a photo's subject; every one is optional.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SubjectCues {
    /// Share of the frame covered by the largest confident person box.
    pub person_area: Option<f32>,
    /// Size in pixels of the largest face.
    pub face_px: Option<u32>,
    /// Summed zero-shot share of the animal prompts.
    pub animal_share: Option<f32>,
    /// Zero-shot share of the person prompt.
    pub person_share: Option<f32>,
}

/// Person wins over animal; no signal means [`Subject::Other`].
pub fn classify_subject(cues: &SubjectCues) -> Subject {
    if cues.person_area.is_some_and(|a| a >= MIN_PERSON_AREA)
        || cues.face_px.is_some_and(|f| f >= MIN_PERSON_FACE_PX)
    {
        return Subject::Person;
    }
    match cues.animal_share {
        Some(a) if a >= MIN_ANIMAL_SHARE && a > cues.person_share.unwrap_or(0.0) => Subject::Animal,
        _ => Subject::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies() {
        let cue = |area, face, animal, person| SubjectCues {
            person_area: area,
            face_px: face,
            animal_share: animal,
            person_share: person,
        };
        let cases = [
            (cue(Some(0.2), None, None, None), Subject::Person),
            (cue(Some(0.01), None, None, None), Subject::Other),
            (cue(None, Some(80), None, None), Subject::Person),
            (cue(None, Some(20), None, None), Subject::Other),
            // A person beats a confident animal.
            (cue(Some(0.3), None, Some(0.9), None), Subject::Person),
            (cue(None, None, Some(0.7), Some(0.1)), Subject::Animal),
            (cue(None, None, Some(0.7), Some(0.8)), Subject::Other),
            (cue(None, None, Some(0.4), None), Subject::Other),
            (SubjectCues::default(), Subject::Other),
        ];
        for (cues, expected) in cases {
            assert_eq!(classify_subject(&cues), expected, "{cues:?}");
        }
    }

    #[test]
    fn names_round_trip() {
        for s in [Subject::Person, Subject::Animal, Subject::Other] {
            assert_eq!(Subject::from_name(s.as_str()), Some(s));
        }
        assert!(Subject::Person.has_pose() && !Subject::Other.has_pose());
    }
}
