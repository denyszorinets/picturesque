//! File formats Picturesque understands, recognized by extension.

use serde::{Deserialize, Serialize};

/// A supported file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaFormat {
    /// Camera RAW (any vendor format, including DNG).
    Raw,
    Jpeg,
    /// HEIC, HEIF and AVIF (all read through libheif).
    Heif,
    Png,
    Tiff,
    Webp,
    /// XMP metadata sidecar.
    Xmp,
    /// Adobe Camera Raw settings sidecar (`IMG_1.acr`). Kept with its photo,
    /// never read or written.
    Acr,
}

/// What a file contributes to a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetRole {
    /// Camera RAW data.
    Raw,
    /// A rendered image (JPEG, HEIC, PNG, TIFF, WebP).
    Image,
    /// Metadata only.
    Sidecar,
}

impl AssetRole {
    /// Stable lowercase name, as used in storage and the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Image => "image",
            Self::Sidecar => "sidecar",
        }
    }
}

const RAW_EXTENSIONS: &[&str] = &[
    "3fr", "ari", "arw", "bay", "cap", "cr2", "cr3", "crw", "dcr", "dcs", "dng", "erf", "fff",
    "gpr", "iiq", "k25", "kdc", "mdc", "mef", "mos", "mrw", "nef", "nrw", "orf", "ori", "pef",
    "raf", "raw", "rw2", "rwl", "sr2", "srf", "srw", "x3f",
];

impl MediaFormat {
    /// Recognizes a file extension (without the dot, any case).
    pub fn from_extension(ext: &str) -> Option<Self> {
        let ext = ext.to_ascii_lowercase();
        let format = match ext.as_str() {
            "jpg" | "jpeg" | "jpe" => Self::Jpeg,
            "heic" | "heif" | "hif" | "avif" => Self::Heif,
            "png" => Self::Png,
            "tif" | "tiff" => Self::Tiff,
            "webp" => Self::Webp,
            "xmp" => Self::Xmp,
            "acr" => Self::Acr,
            e if RAW_EXTENSIONS.contains(&e) => Self::Raw,
            _ => return None,
        };
        Some(format)
    }

    /// Recognizes a file name by its last extension.
    pub fn from_file_name(name: &str) -> Option<Self> {
        let (_, ext) = name.rsplit_once('.')?;
        Self::from_extension(ext)
    }

    /// Stable lowercase name, as used in storage and the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Jpeg => "jpeg",
            Self::Heif => "heif",
            Self::Png => "png",
            Self::Tiff => "tiff",
            Self::Webp => "webp",
            Self::Xmp => "xmp",
            Self::Acr => "acr",
        }
    }

    /// Inverse of [`MediaFormat::as_str`].
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Raw,
            Self::Jpeg,
            Self::Heif,
            Self::Png,
            Self::Tiff,
            Self::Webp,
            Self::Xmp,
            Self::Acr,
        ]
        .into_iter()
        .find(|f| f.as_str() == name)
    }

    /// Whether this is an XMP sidecar, the only sidecar format whose
    /// content Picturesque reads and writes.
    pub fn is_xmp(self) -> bool {
        self == Self::Xmp
    }

    pub fn role(self) -> AssetRole {
        match self {
            Self::Raw => AssetRole::Raw,
            Self::Xmp | Self::Acr => AssetRole::Sidecar,
            Self::Jpeg | Self::Heif | Self::Png | Self::Tiff | Self::Webp => AssetRole::Image,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_extensions_case_insensitively() {
        assert_eq!(MediaFormat::from_extension("CR3"), Some(MediaFormat::Raw));
        assert_eq!(MediaFormat::from_extension("dng"), Some(MediaFormat::Raw));
        assert_eq!(MediaFormat::from_extension("JPEG"), Some(MediaFormat::Jpeg));
        assert_eq!(MediaFormat::from_extension("HEIC"), Some(MediaFormat::Heif));
        assert_eq!(MediaFormat::from_extension("tif"), Some(MediaFormat::Tiff));
        assert_eq!(MediaFormat::from_extension("xmp"), Some(MediaFormat::Xmp));
        assert_eq!(MediaFormat::from_extension("ACR"), Some(MediaFormat::Acr));
        assert_eq!(MediaFormat::Acr.role(), AssetRole::Sidecar);
        assert_eq!(MediaFormat::from_name("acr"), Some(MediaFormat::Acr));
        assert!(!MediaFormat::Acr.is_xmp());
    }

    #[test]
    fn ignores_unsupported_extensions() {
        assert_eq!(MediaFormat::from_extension("mov"), None);
        assert_eq!(MediaFormat::from_extension("txt"), None);
        assert_eq!(MediaFormat::from_file_name("README"), None);
    }

    #[test]
    fn uses_the_last_extension_of_a_file_name() {
        assert_eq!(
            MediaFormat::from_file_name("IMG_1.CR3.xmp"),
            Some(MediaFormat::Xmp)
        );
        assert_eq!(
            MediaFormat::from_file_name("holiday.final.JPG"),
            Some(MediaFormat::Jpeg)
        );
    }

    #[test]
    fn maps_formats_to_roles() {
        assert_eq!(MediaFormat::Raw.role(), AssetRole::Raw);
        assert_eq!(MediaFormat::Webp.role(), AssetRole::Image);
        assert_eq!(MediaFormat::Xmp.role(), AssetRole::Sidecar);
    }

    #[test]
    fn names_round_trip() {
        for f in [
            MediaFormat::Raw,
            MediaFormat::Jpeg,
            MediaFormat::Heif,
            MediaFormat::Png,
            MediaFormat::Tiff,
            MediaFormat::Webp,
            MediaFormat::Xmp,
        ] {
            assert_eq!(MediaFormat::from_name(f.as_str()), Some(f));
        }
        assert_eq!(MediaFormat::from_name("gif"), None);
        assert_eq!(AssetRole::Sidecar.as_str(), "sidecar");
    }
}
