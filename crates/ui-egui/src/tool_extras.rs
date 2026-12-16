//! Stand-in for the brush settings this pass adds to the engine (alpha resolution, alpha variation, channel sources, preset kinds), kept in egui memory so the panels can be built and pictured before the engine fields exist

use std::collections::BTreeMap;

use texturecraft_engine::core::{Channel, Source};
use texturecraft_engine::paint::BrushAlpha;

/// The alpha's resolution modes, in the switch's order
pub const RESOLUTION_AUTO: usize = 0;
pub const RESOLUTION_CUSTOM: usize = 2;

/// The Along stroke orders, in the list's order
pub const ORDER_SINGLE: usize = 0;
pub const ORDER_RANDOM_PER_STROKE: usize = 1;
pub const ORDER_RANDOM_PER_STAMP: usize = 2;

/// A saved preset's kind, as the presets list groups them
pub const KIND_BRUSH: usize = 0;
pub const KIND_TOOL: usize = 1;
pub const KIND_MATERIAL: usize = 2;

/// The factor a Custom resolution starts at: half the texture set
const DEFAULT_CUSTOM_FACTOR: i8 = -1;

/// One alpha of the Variation list
#[derive(Clone, Debug, PartialEq)]
pub enum VariationAlpha {
    Shape(BrushAlpha),
    Library(String),
    Image(String),
}

/// The settings the panels show, until they live on the brush
#[derive(Clone, Debug)]
pub struct ToolExtras {
    /// Auto, Texture Set or Custom
    pub resolution: usize,
    /// Custom's power of two from the texture set's size
    pub custom_factor: i8,
    /// Single, Random per stroke, Random per stamp, In order per stroke, In order per stamp
    pub order: usize,
    pub alphas: Vec<VariationAlpha>,
    pub seed: u32,
    /// A picture or procedural painted on a channel instead of its value
    pub sources: BTreeMap<Channel, Source>,
    /// Saved presets that are not brush presets, by name
    pub kinds: BTreeMap<String, usize>,
}

impl Default for ToolExtras {
    fn default() -> ToolExtras {
        ToolExtras {
            resolution: RESOLUTION_AUTO,
            custom_factor: DEFAULT_CUSTOM_FACTOR,
            order: ORDER_SINGLE,
            alphas: Vec::new(),
            seed: 0,
            sources: BTreeMap::new(),
            kinds: BTreeMap::new(),
        }
    }
}

fn id() -> egui::Id {
    egui::Id::unique("tool_extras")
}

/// The settings now
pub fn get(ctx: &egui::Context) -> ToolExtras {
    ctx.data(|data| data.get_temp(id())).unwrap_or_default()
}

/// Replaces the settings
pub fn set(ctx: &egui::Context, extras: ToolExtras) {
    ctx.data_mut(|data| data.insert_temp(id(), extras));
}

/// Edits the settings in place
pub fn edit(ctx: &egui::Context, change: impl FnOnce(&mut ToolExtras)) {
    let mut extras = get(ctx);
    change(&mut extras);
    set(ctx, extras);
}

/// A saved preset's kind (brush unless marked otherwise)
pub fn kind_of(ctx: &egui::Context, name: &str) -> usize {
    get(ctx).kinds.get(name).copied().unwrap_or(KIND_BRUSH)
}
