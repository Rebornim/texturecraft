use texturecraft_core::GeometryMask;
use texturecraft_geom::NO_TRI;

use super::Inputs;

/// A layer's geometry mask resolved for the mesh and atlas it is drawn on
pub(super) enum ShownOn {
    /// Whether each submesh shows it
    Parts(Vec<bool>),
    /// Whether each atlas block shows it, row by row
    Blocks { block_size: [u32; 2], columns: u32, shown: Vec<bool> },
}

impl ShownOn {
    pub(super) fn of(inputs: &Inputs<'_>, mask: &GeometryMask) -> ShownOn {
        match mask {
            GeometryMask::Parts(names) => ShownOn::Parts(inputs.mesh.submeshes.iter().map(|submesh| names.contains(&submesh.name)).collect()),
            GeometryMask::UvTiles { tiles } => {
                let grid = GeometryMask::block_grid(inputs.tile_grid());
                ShownOn::Blocks { block_size: inputs.block_size(), columns: grid.cols, shown: GeometryMask::shown_blocks(tiles, grid) }
            }
        }
    }

    /// Whether the layer shows on texel (x, y); one no triangle or submesh covers counts as shown
    pub(super) fn holds(&self, inputs: &Inputs<'_>, x: u32, y: u32) -> bool {
        match self {
            ShownOn::Parts(allowed) => in_parts(inputs, allowed, x, y),
            ShownOn::Blocks { block_size, columns, shown } => {
                let block = y / block_size[1].max(1) * columns + x / block_size[0].max(1);
                shown.get(block as usize).copied().unwrap_or(false)
            }
        }
    }
}

/// Whether the texel's triangle lies in a submesh `allowed` marks
fn in_parts(inputs: &Inputs<'_>, allowed: &[bool], x: u32, y: u32) -> bool {
    let gbuf = inputs.gbuf;
    let triangle = gbuf.tri.get((y * gbuf.width + x) as usize).copied().unwrap_or(NO_TRI);
    if triangle == NO_TRI {
        return true;
    }

    let first = triangle.saturating_mul(3);
    let submeshes = &inputs.mesh.submeshes;
    let holds = |index: usize| submeshes.get(index).is_some_and(|submesh| submesh.start <= first && first < submesh.start.saturating_add(submesh.count));

    // Submeshes are in index order; anything else is searched
    let index = submeshes
        .partition_point(|submesh| submesh.start <= first)
        .checked_sub(1)
        .filter(|index| holds(*index))
        .or_else(|| (0..submeshes.len()).find(|index| holds(*index)));
    index.and_then(|index| allowed.get(index).copied()).unwrap_or(true)
}
