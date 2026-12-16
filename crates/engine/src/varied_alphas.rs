//! The alphas a stroke varies between (Alpha › Variation), ready to stamp, and which one each stamp takes

use std::sync::Arc;

use texturecraft_compose::{ImageRes, ImageStore};
use texturecraft_paint::alpha_variation::{AlphaVariation, MAX_VARIATION_SIDE, VariationAlpha};
use texturecraft_paint::alphas::{self, AlphaImage, LibraryAlphaParams};
use texturecraft_paint::{AlphaParams, BrushAlpha, BrushSettings, Shape};

/// One listed alpha with its pixels
struct VariedAlpha {
    shape: BrushAlpha,
    image: Option<Arc<ImageRes>>,
    library: Option<Arc<AlphaImage>>,
}

/// A stroke's listed alphas and the order its stamps take them in
pub(crate) struct VariedAlphas {
    variation: AlphaVariation,
    /// The strokes painted before this one, which a per-stroke order picks by
    stroke: u32,
    alphas: Vec<VariedAlpha>,
}

impl VariedAlphas {
    /// The alphas `settings` varies between on a `set`, `stroke` being the stroke's number; None when the brush keeps one alpha. Every library alpha renders at one side, so a stroke never mixes sharpness. A listed image that is gone is skipped
    pub(crate) fn new(settings: &BrushSettings, images: &ImageStore, set: (u32, u32), stroke: u32) -> Option<VariedAlphas> {
        let mut variation = settings.alpha_variation.sanitized();
        variation.retain_images(|name| images.contains_key(name));
        if !variation.varies() {
            return None;
        }

        let side = settings.alpha_resolution.cpu_side(settings.size, set).min(MAX_VARIATION_SIDE) as usize;
        let alphas = variation
            .alphas
            .iter()
            .map(|alpha| match alpha {
                VariationAlpha::Shape(shape) => VariedAlpha { shape: *shape, image: None, library: None },
                VariationAlpha::Library(id) => VariedAlpha {
                    shape: BrushAlpha::Round,
                    image: None,
                    library: alphas::find(id).map(|alpha| alpha.configured_image(&LibraryAlphaParams::new(), side)),
                },
                VariationAlpha::Image(name) => VariedAlpha { shape: BrushAlpha::Round, image: images.get(name).cloned(), library: None },
            })
            .collect();
        Some(VariedAlphas { variation, stroke, alphas })
    }

    /// The shape the stamp with `seed` takes, under the brush's alpha `params`
    pub(crate) fn shape(&self, seed: u32, params: AlphaParams) -> Shape<'_> {
        let alpha = self.alphas.get(self.variation.pick(self.stroke, seed));
        let shape = alpha.map_or(BrushAlpha::Round, |alpha| alpha.shape);
        Shape::new(shape, alpha.and_then(|alpha| alpha.image.as_deref()), alpha.and_then(|alpha| alpha.library.as_deref()), params)
    }

    /// `stamps` in runs of consecutive stamps that take the same alpha (`seed` reads a stamp's seed), each with its shape: painting run by run keeps the stamps' order
    pub(crate) fn runs<'s, T>(
        &'s self,
        stamps: &'s [T],
        seed: impl Fn(&T) -> u32 + Copy + 's,
        params: AlphaParams,
    ) -> impl Iterator<Item = (Shape<'s>, &'s [T])> {
        let index = move |stamp: &T| self.variation.pick(self.stroke, seed(stamp));
        stamps.chunk_by(move |a, b| index(a) == index(b)).filter_map(move |run| Some((self.shape(seed(run.first()?), params), run)))
    }
}
