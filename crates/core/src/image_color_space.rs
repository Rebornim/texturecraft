use serde::{Deserialize, Serialize};

use crate::ChannelKind;

/// How a fill reads the values of an image: as its file says, as they are, or from a named color space
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageColorSpace {
    /// Color channels decode an 8/16-bit image from sRGB, everything else is read as stored
    #[default]
    Auto,
    /// Values as stored, never converted
    Raw,
    Srgb,
    LinearRec709,
    AcesCg,
    Aces2065,
}

impl ImageColorSpace {
    pub const ALL: [ImageColorSpace; 6] =
        [ImageColorSpace::Auto, ImageColorSpace::Raw, ImageColorSpace::Srgb, ImageColorSpace::LinearRec709, ImageColorSpace::AcesCg, ImageColorSpace::Aces2065];

    /// The choices of a channel of `kind`: gray values have no primaries to convert, normals no color space at all
    pub fn choices(kind: ChannelKind) -> &'static [ImageColorSpace] {
        match kind {
            ChannelKind::Color => &Self::ALL,
            ChannelKind::Scalar | ChannelKind::Signed => &[ImageColorSpace::Auto, ImageColorSpace::Raw, ImageColorSpace::Srgb],
            ChannelKind::NormalMap => &[],
        }
    }

    /// Stable id for commands and inspect (the named spaces as the texture export names them)
    pub fn id(self) -> &'static str {
        match self {
            ImageColorSpace::Auto => "auto",
            ImageColorSpace::Raw => "raw",
            ImageColorSpace::Srgb => "sRGB",
            ImageColorSpace::LinearRec709 => "Linear Rec.709",
            ImageColorSpace::AcesCg => "ACEScg",
            ImageColorSpace::Aces2065 => "ACES2065-1",
        }
    }

    /// A choice by id, ignoring case, spaces and punctuation
    pub fn parse(id: &str) -> Option<ImageColorSpace> {
        let key = |text: &str| text.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        let wanted = key(id);
        ImageColorSpace::ALL.into_iter().find(|space| key(space.id()) == wanted)
    }

    /// This choice where a channel of `kind` offers it, else [`ImageColorSpace::Auto`]
    pub fn kept_for(self, kind: ChannelKind) -> ImageColorSpace {
        if ImageColorSpace::choices(kind).contains(&self) { self } else { ImageColorSpace::Auto }
    }

    pub fn is_auto(&self) -> bool {
        *self == ImageColorSpace::Auto
    }
}
