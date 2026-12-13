//! What a photo is mainly of; decides whether it has a pose level.

use crate::clip::Embedding;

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

/// CLIP zero-shot prompts, one per kind of subject. Their order is part of
/// the contract of [`zero_shot_cues`]: the index of a prompt in this list.
pub const SUBJECT_PROMPTS: [(&str, PromptKind); 12] = [
    ("a photo of a person", PromptKind::Person),
    ("a photo of an animal", PromptKind::Animal),
    ("a photo of a dog", PromptKind::Animal),
    ("a photo of a cat", PromptKind::Animal),
    ("a photo of a bird", PromptKind::Animal),
    ("a photo of a horse", PromptKind::Animal),
    ("a photo of a car", PromptKind::Other),
    ("a photo of a street", PromptKind::Other),
    ("a photo of a landscape", PromptKind::Other),
    ("a photo of a building", PromptKind::Other),
    ("a photo of food", PromptKind::Other),
    ("a photo of an object", PromptKind::Other),
];

/// What a zero-shot prompt stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
    Person,
    Animal,
    Other,
}

/// CLIP's learned temperature: cosine similarities are scaled by this
/// before the softmax over the prompts.
const LOGIT_SCALE: f32 = 100.0;

/// Fills the CLIP cues of `cues` from the image embedding and the embeddings
/// of [`SUBJECT_PROMPTS`] (same order): the softmax share of the person
/// prompt and the summed share of the animal prompts. Leaves them `None`
/// when the prompt embeddings do not match the prompt list.
pub fn zero_shot_cues(image: &Embedding, prompts: &[Embedding], cues: &mut SubjectCues) {
    if prompts.len() != SUBJECT_PROMPTS.len() {
        return;
    }
    let logits: Vec<f32> = prompts
        .iter()
        .map(|p| image.similarity(p) * LOGIT_SCALE)
        .collect();
    let top = logits.iter().copied().fold(f32::MIN, f32::max);
    let exp: Vec<f32> = logits.iter().map(|l| (l - top).exp()).collect();
    let total: f32 = exp.iter().sum();
    let share = |kind: PromptKind| {
        SUBJECT_PROMPTS
            .iter()
            .zip(&exp)
            .filter(|((_, k), _)| *k == kind)
            .map(|(_, e)| e / total)
            .sum::<f32>()
    };
    cues.person_share = Some(share(PromptKind::Person));
    cues.animal_share = Some(share(PromptKind::Animal));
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
    fn zero_shot_shares_follow_the_nearest_prompt() {
        // One axis per prompt: the image points at prompt `hot`.
        let unit = |hot: usize| {
            let mut v = vec![0.0f32; SUBJECT_PROMPTS.len()];
            v[hot] = 1.0;
            Embedding::new(&v).unwrap()
        };
        let prompts: Vec<Embedding> = (0..SUBJECT_PROMPTS.len()).map(unit).collect();
        let cues_for = |hot: usize| {
            let mut cues = SubjectCues::default();
            zero_shot_cues(&unit(hot), &prompts, &mut cues);
            cues
        };
        // A dog: animal wins; a street: neither.
        let dog = cues_for(2);
        assert!(dog.animal_share.unwrap() > 0.99);
        assert_eq!(classify_subject(&dog), Subject::Animal);
        let street = cues_for(7);
        assert!(street.animal_share.unwrap() < 0.01);
        assert_eq!(classify_subject(&street), Subject::Other);
        // Mismatched prompt list: no cues.
        let mut none = SubjectCues::default();
        zero_shot_cues(&unit(0), &prompts[..3], &mut none);
        assert_eq!(none, SubjectCues::default());
    }

    #[test]
    fn names_round_trip() {
        for s in [Subject::Person, Subject::Animal, Subject::Other] {
            assert_eq!(Subject::from_name(s.as_str()), Some(s));
        }
        assert!(Subject::Person.has_pose() && !Subject::Other.has_pose());
    }
}
