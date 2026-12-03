//! An environment ready to upload: its prefiltered levels packed as the GPU texture's texels

use texturecraft_compose::ImageRes;
use texturecraft_compose::environment_sky;
use texturecraft_core::starter_environment::StarterEnvironment;
use texturecraft_core::starter_key_light::StarterKeyLight;

use super::{EnvImage, EnvLight, LodCurve, Prefiltered, environment};

/// Bytes of one packed texel: four f16 channels
const PACKED_TEXEL_BYTES: usize = 8;

/// An environment ready to upload: what [`Prefiltered`] holds, with each level packed as the GPU texture's f16 RGBA texels
#[derive(Clone, Debug)]
pub struct PreparedEnvironment {
    /// The environment's name (a starter or built-in one, or `resource:<name>`)
    pub name: String,
    /// Whether the levels come from an image rather than a built-in environment drawn in code
    pub is_image: bool,
    /// Each level's width, height and texels, finest first
    pub levels: Vec<(u32, u32, Vec<u8>)>,
    pub curve: LodCurve,
    pub sh: [[f32; 3]; 9],
    pub light: EnvLight,
}

impl PreparedEnvironment {
    /// Filters environment `name`: `image` when it holds a usable one (an import or a starter file), else the built-in of that name
    pub fn new(name: &str, image: Option<&ImageRes>) -> PreparedEnvironment {
        let imported = image.and_then(|image| EnvImage::from_rgba(image.width, image.height, &image.rgba, image.srgb));
        let is_image = imported.is_some();
        let filtered = match imported {
            Some(env) => Prefiltered::lit_image(env, StarterEnvironment::find(name).map_or(StarterKeyLight::FromImage, |entry| entry.key_light)),
            None => Prefiltered::built_in(&environment(name, environment_sky::VIEWPORT_WIDTH)),
        };

        let pack = |level: &EnvImage| -> Vec<u8> {
            let mut bytes = Vec::with_capacity(level.data.len() * PACKED_TEXEL_BYTES);
            bytes.extend(level.data.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).flat_map(|v| half::f16::from_f32(v).to_le_bytes()));
            bytes
        };
        PreparedEnvironment {
            name: name.to_owned(),
            is_image,
            levels: filtered.levels.into_iter().map(|level| (level.width, level.height, pack(&level))).collect(),
            curve: filtered.curve,
            sh: filtered.sh,
            light: filtered.light,
        }
    }
}
