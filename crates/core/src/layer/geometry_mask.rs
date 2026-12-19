use serde::{Deserialize, Serialize};

use crate::project::TileGrid;

/// Where a layer shows on the mesh: on named parts, or on UV tiles
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GeometryMask {
    /// Submesh names, saved as a plain list
    Parts(Vec<String>),
    /// UDIM numbers, saved as `{"UvTiles": [1001]}`
    UvTiles {
        #[serde(rename = "UvTiles")]
        tiles: Vec<u32>,
    },
}

impl GeometryMask {
    /// The grid of a set without UV tiles: its one tile is 1001
    const SINGLE_TILE: TileGrid = TileGrid { col: 0, row: 0, cols: 1, rows: 1 };

    /// The mesh parts it names, unless it lists UV tiles
    pub fn parts(&self) -> Option<&[String]> {
        match self {
            GeometryMask::Parts(parts) => Some(parts),
            GeometryMask::UvTiles { .. } => None,
        }
    }

    /// The UV tiles it lists, unless it names mesh parts
    pub fn uv_tiles(&self) -> Option<&[u32]> {
        match self {
            GeometryMask::Parts(_) => None,
            GeometryMask::UvTiles { tiles } => Some(tiles),
        }
    }

    /// The grid the blocks of `set_grid` count in: a set without UV tiles has one block
    pub fn block_grid(set_grid: Option<TileGrid>) -> TileGrid {
        set_grid.unwrap_or(Self::SINGLE_TILE)
    }

    /// Whether `tiles` hold each atlas block of `grid`, row by row; tiles outside the grid are ignored
    pub fn shown_blocks(tiles: &[u32], grid: TileGrid) -> Vec<bool> {
        let mut shown = vec![false; (grid.cols * grid.rows) as usize];
        for (column, row) in tiles.iter().filter_map(|tile| grid.block(*tile)) {
            if let Some(block) = shown.get_mut((row * grid.cols + column) as usize) {
                *block = true;
            }
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_keep_the_saved_form_they_had_and_tiles_have_their_own() {
        let parts: GeometryMask = serde_json::from_str(r#"["Lid","Body"]"#).unwrap();
        let tiles: GeometryMask = serde_json::from_str(r#"{"UvTiles":[1001,1012]}"#).unwrap();

        assert_eq!(parts.parts(), Some(["Lid".to_owned(), "Body".to_owned()].as_slice()));
        assert_eq!(tiles.uv_tiles(), Some([1001, 1012].as_slice()));
        assert_eq!(serde_json::to_string(&parts).unwrap(), r#"["Lid","Body"]"#);
        assert_eq!(serde_json::to_string(&tiles).unwrap(), r#"{"UvTiles":[1001,1012]}"#);

        // A layer hidden everywhere was saved as an empty list
        assert_eq!(serde_json::from_str::<GeometryMask>("[]").unwrap(), GeometryMask::Parts(Vec::new()));
    }

    #[test]
    fn blocks_follow_the_atlas_and_ignore_tiles_outside_it() {
        let grid = TileGrid::of(&[1001, 1012]).unwrap();

        // The atlas has the higher tile row on top
        assert_eq!(GeometryMask::shown_blocks(&[1012, 1005, 0, u32::MAX], grid), [false, true, false, false]);
        assert_eq!(GeometryMask::shown_blocks(&[1001], GeometryMask::block_grid(None)), [true]);
        assert_eq!(GeometryMask::shown_blocks(&[1002], GeometryMask::block_grid(None)), [false]);
    }
}
