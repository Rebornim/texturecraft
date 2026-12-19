use serde_json::{Value, json};
use texturecraft_engine::Session;
use texturecraft_engine::core::{GeometryMask, Layer};

use super::GeometryLimit;

/// The tile a texture set without UV tiles counts as
const SINGLE_TILE: u32 = 1001;

/// The UV tiles and mesh parts a layer can be limited to, and its geometry mask
pub(crate) struct LayerGeometry {
    pub(crate) layer: u64,
    pub(crate) texture_set: usize,
    pub(crate) tiles: Vec<u32>,
    pub(crate) parts: Vec<String>,
    pub(crate) mask: Option<GeometryMask>,
    /// Whether the texture set has UV tiles: a tile mask left from when it had can only be cleared
    pub(crate) tiled: bool,
}

impl LayerGeometry {
    pub(crate) fn of(session: &Session, layer: &Layer) -> Self {
        let project = &session.doc.project;
        let texture_set = project.locate(layer.id).map_or(session.ts(), |(texture_set, _, _)| texture_set);
        let mut tiles = project.texture_sets.get(texture_set).map(|set| set.uv_tiles.clone()).unwrap_or_default();
        tiles.sort_unstable();
        let tiled = !tiles.is_empty();
        if !tiled {
            tiles.push(SINGLE_TILE);
        }

        LayerGeometry {
            layer: layer.id.0,
            texture_set,
            tiles,
            parts: texturecraft_engine::set_cmds::parts(session, texture_set),
            mask: layer.geometry_mask.clone(),
            tiled,
        }
    }

    /// Whether UV tiles are offered: the set has several, or the layer has a tile mask to clear
    pub(crate) fn offers_tiles(&self) -> bool {
        self.tiles.len() > 1 || self.mask.as_ref().is_some_and(|mask| mask.uv_tiles().is_some())
    }

    /// What the layer is limited by: its mask decides, else `chosen` where tiles are offered
    pub(crate) fn limit(&self, chosen: GeometryLimit) -> GeometryLimit {
        match &self.mask {
            Some(GeometryMask::UvTiles { .. }) => GeometryLimit::UvTiles,
            Some(GeometryMask::Parts(_)) => GeometryLimit::MeshParts,
            None if self.offers_tiles() => chosen,
            None => GeometryLimit::MeshParts,
        }
    }

    pub(crate) fn tile_shown(&self, tile: u32) -> bool {
        self.mask.as_ref().and_then(GeometryMask::uv_tiles).is_none_or(|shown| shown.contains(&tile))
    }

    pub(crate) fn part_shown(&self, part: &str) -> bool {
        self.mask.as_ref().and_then(GeometryMask::parts).is_none_or(|shown| shown.iter().any(|name| name == part))
    }

    /// `layer.set`'s `geometryMask` with `tile` switched; null once the layer shows on every tile
    pub(crate) fn with_tile_switched(&self, tile: u32) -> Value {
        let shown: Vec<u32> = self.tiles.iter().copied().filter(|other| self.tile_shown(*other) != (*other == tile)).collect();
        if shown.len() == self.tiles.len() { Value::Null } else { json!({ "uvTiles": shown }) }
    }

    /// `layer.set`'s `geometryMask` with `part` switched; null once the layer shows on every part
    pub(crate) fn with_part_switched(&self, part: &str) -> Value {
        let shown: Vec<&String> = self.parts.iter().filter(|other| self.part_shown(other) != (other.as_str() == part)).collect();
        if shown.len() == self.parts.len() { Value::Null } else { json!(shown) }
    }
}
