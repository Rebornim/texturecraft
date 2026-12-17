//! How one prefiltered level samples its source

use std::f32::consts::{PI, TAU};

use super::hammersley;

/// How one prefiltered level samples its source: the GGX lobe's alpha, the samples per texel, whether they read the pyramid trilinearly, and the finest pyramid level they read
#[derive(Clone, Copy, Debug)]
pub(super) struct Lobe {
    pub(super) alpha: f32,
    pub(super) samples: u32,
    pub(super) trilinear: bool,
    pub(super) min_lod: f32,
}

impl Lobe {
    /// The samples whose light reaches the surface, for a source of `source_texels` read from a pyramid whose coarsest level is `top_lod`: each one's half vector around +z (n = v) and the pyramid level it reads, the same for every texel of the level
    pub(super) fn taps(self, source_texels: f32, top_lod: f32) -> Vec<[f32; 4]> {
        let Lobe { alpha, samples, trilinear, min_lod } = self;
        // A mirror's lobe is kept a sliver wide so its density stays finite
        let alpha = alpha.max(1e-3);
        let texel_solid_angle = 4.0 * PI / source_texels;
        (0..samples)
            .filter_map(|i| {
                let sequence = hammersley(i, samples);
                let phi = TAU * sequence.x;
                let cos_t = ((1.0 - sequence.y) / (1.0 + (alpha * alpha - 1.0) * sequence.y)).max(0.0).sqrt();
                let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
                if 2.0 * cos_t * cos_t - 1.0 <= 0.0 {
                    return None;
                }

                // The floors keep a sample's density and solid angle finite at the lobe's grazing edge
                let ggx_density = alpha * alpha / (PI * ((cos_t * cos_t) * (alpha * alpha - 1.0) + 1.0).powi(2)).max(1e-8);
                let sample_solid_angle = 1.0 / (samples as f32 * ggx_density / 4.0 + 1e-6);
                let lod = (0.5 * (sample_solid_angle / texel_solid_angle).log2() + 1.0).max(min_lod).clamp(0.0, top_lod);
                let lod = if trilinear { lod } else { lod.round() };
                Some([sin_t * phi.cos(), sin_t * phi.sin(), cos_t, lod])
            })
            .collect()
    }
}
