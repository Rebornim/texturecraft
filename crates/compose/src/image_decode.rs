use texturecraft_core::{ChannelKind, ImageColorSpace};
use texturecraft_texel::{ColorSpace, srgb_to_linear};

/// What turns an image's stored values into a channel's working values
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageDecode {
    /// Values as stored
    Stored,
    /// The sRGB curve, whose halved levels are averaged as light
    Srgb,
    /// Linear values with the primaries of another color space
    Primaries(ColorSpace),
}

impl ImageDecode {
    /// How a channel of `kind` reads an image set to `space`, which `srgb` says is sRGB-encoded (`ImageRes::srgb`)
    pub fn new(space: ImageColorSpace, kind: ChannelKind, srgb: bool) -> ImageDecode {
        match (kind, space) {
            (ChannelKind::NormalMap, _) => ImageDecode::Stored,
            (_, ImageColorSpace::Srgb) => ImageDecode::Srgb,
            (ChannelKind::Color, ImageColorSpace::Auto) if srgb => ImageDecode::Srgb,
            (ChannelKind::Color, ImageColorSpace::AcesCg) => ImageDecode::Primaries(ColorSpace::AcesCg),
            (ChannelKind::Color, ImageColorSpace::Aces2065) => ImageDecode::Primaries(ColorSpace::Aces2065),
            _ => ImageDecode::Stored,
        }
    }

    pub fn apply(self, rgb: [f32; 3]) -> [f32; 3] {
        match self {
            ImageDecode::Stored => rgb,
            ImageDecode::Srgb => rgb.map(srgb_to_linear),
            ImageDecode::Primaries(space) => space.to_linear_rec709(rgb),
        }
    }
}
