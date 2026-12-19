use texturecraft_core::GeometryMask;
use texturecraft_core::project::{TextureSet, TileGrid};

use super::{Mesh, UvGBuffer};

/// Why the CPU composites a set whose tile mask cuts through a triangle
const CROSSING_TRIANGLE: &str = "A triangle crosses the UV tiles a layer is limited to.";

/// The geometry masks of a program, each resolved to one bit per triangle
#[derive(Debug, Default)]
pub(super) struct GeometryMasks {
    /// Each mask with the number of the folder mask it lies in (0 for none), always an earlier one
    masks: Vec<(u32, GeometryMask)>,
    /// The set's material, whose triangles lie on its atlas
    material: usize,
    grid: Option<TileGrid>,
    pub(super) words: Vec<u32>,
    pub(super) stride: usize,
}

impl GeometryMasks {
    pub(super) fn of(set: &TextureSet) -> Self {
        GeometryMasks { material: set.material, grid: set.tile_grid(), ..Self::default() }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.masks.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.masks.clear();
    }

    /// The number of `own` inside `inherited`, the mask of a passthrough folder around it; zero shows everywhere
    pub(super) fn register(&mut self, inherited: u32, own: Option<&GeometryMask>) -> u32 {
        let Some(own) = own else { return inherited };
        if let Some(index) = self.masks.iter().position(|(parent, mask)| *parent == inherited && mask == own) {
            return index as u32 + 1;
        }

        self.masks.push((inherited, own.clone()));
        self.masks.len() as u32
    }

    /// Writes each mask's row of triangle bits; an error names why the GPU cannot draw them
    pub(super) fn resolve(&mut self, mesh: &Mesh, gbuf: &UvGBuffer) -> Result<(), &'static str> {
        self.words.clear();
        if self.masks.is_empty() {
            return Ok(());
        }

        let triangles = mesh.triangle_count();
        self.stride = triangles.div_ceil(32).max(1);
        self.words.reserve(self.masks.len() * self.stride);
        let grid = GeometryMask::block_grid(self.grid);
        let has_tile_mask = self.masks.iter().any(|(_, mask)| mask.uv_tiles().is_some());
        let blocks = if has_tile_mask { triangle_blocks(mesh, self.material, grid, gbuf) } else { Vec::new() };

        for (parent, mask) in &self.masks {
            let mut row = match parent.checked_sub(1) {
                Some(parent) => {
                    let start = parent as usize * self.stride;
                    self.words.get(start..start + self.stride).map_or_else(|| vec![u32::MAX; self.stride], <[u32]>::to_vec)
                }
                None => vec![u32::MAX; self.stride],
            };
            match mask {
                GeometryMask::Parts(names) => hide_other_parts(&mut row, names, mesh),
                GeometryMask::UvTiles { tiles } => hide_other_tiles(&mut row, &GeometryMask::shown_blocks(tiles, grid), grid, &blocks)?,
            }
            self.words.extend(row);
        }
        Ok(())
    }
}

/// Clears the bits of the triangles in no part of `names`
fn hide_other_parts(row: &mut [u32], names: &[String], mesh: &Mesh) {
    let triangles = mesh.triangle_count();
    let parts = &mesh.submeshes;
    let ordered = parts.windows(2).all(|pair| pair[0].start.saturating_add(pair[0].count) <= pair[1].start);
    if ordered {
        for part in parts.iter().filter(|part| !names.contains(&part.name)) {
            let first = part.start.div_ceil(3) as usize;
            let end = (part.start.saturating_add(part.count).div_ceil(3) as usize).min(triangles);
            if first >= end {
                continue;
            }

            for (index, word) in row.iter_mut().enumerate().take(end.div_ceil(32)).skip(first / 32) {
                let start_bit = first.saturating_sub(index * 32);
                let end_bit = (end - index * 32).min(32);
                *word &= !((u32::MAX << start_bit) & (u32::MAX >> (32 - end_bit)));
            }
        }
        return;
    }

    // Match the CPU's lookup even for overlapping or out-of-order submeshes
    let allowed: Vec<bool> = parts.iter().map(|part| names.contains(&part.name)).collect();
    for triangle in 0..triangles {
        let first = triangle as u32 * 3;
        let holds = |index: usize| parts.get(index).is_some_and(|part| part.start <= first && first < part.start.saturating_add(part.count));
        let part = parts
            .partition_point(|part| part.start <= first)
            .checked_sub(1)
            .filter(|index| holds(*index))
            .or_else(|| (0..parts.len()).find(|index| holds(*index)));
        if part.and_then(|index| allowed.get(index)) == Some(&false) {
            row[triangle / 32] &= !(1 << (triangle % 32));
        }
    }
}

/// Clears the bits of the triangles on hidden blocks; one bit cannot show half a triangle, so one on both kinds is an error
fn hide_other_tiles(row: &mut [u32], shown: &[bool], grid: TileGrid, blocks: &[Option<BlockSpan>]) -> Result<(), &'static str> {
    for (triangle, span) in blocks.iter().enumerate().filter_map(|(triangle, span)| Some((triangle, span.as_ref()?))) {
        let (word, bit) = (triangle / 32, 1 << (triangle % 32));

        // A folder around it may hide the whole triangle already
        if row[word] & bit == 0 {
            continue;
        }

        let mut covered = (span.top..=span.bottom).flat_map(|y| (span.left..=span.right).map(move |x| shown.get((y * grid.cols + x) as usize) == Some(&true)));
        let first = covered.next().unwrap_or(false);
        if covered.any(|is_shown| is_shown != first) {
            return Err(CROSSING_TRIANGLE);
        }

        if !first {
            row[word] &= !bit;
        }
    }
    Ok(())
}

/// The atlas blocks whose texel centres a triangle's bounds hold, both ends included
#[derive(Clone, Copy, Debug)]
struct BlockSpan {
    left: u32,
    right: u32,
    top: u32,
    bottom: u32,
}

/// Each triangle's blocks on the atlas `gbuf` covers; None where it covers no texel of material `material`
fn triangle_blocks(mesh: &Mesh, material: usize, grid: TileGrid, gbuf: &UvGBuffer) -> Vec<Option<BlockSpan>> {
    let mut spans = vec![None; mesh.triangle_count()];
    for triangle in mesh.triangles_of(material) {
        let Some([a, b, c]) = mesh.tri(triangle) else { continue };
        let (Some(a), Some(b), Some(c)) = (mesh.uvs.get(a), mesh.uvs.get(b), mesh.uvs.get(c)) else { continue };
        let across = covered_blocks([a.x, b.x, c.x], gbuf.width, grid.cols);
        let down = covered_blocks([a.y, b.y, c.y], gbuf.height, grid.rows);
        if let (Some((left, right)), Some((top, bottom)), Some(span)) = (across, down, spans.get_mut(triangle)) {
            *span = Some(BlockSpan { left, right, top, bottom });
        }
    }
    spans
}

/// The first and last of `blocks` along one axis of `size` texels with a texel centre between the corners' `coordinates`
fn covered_blocks(coordinates: [f32; 3], size: u32, blocks: u32) -> Option<(u32, u32)> {
    let low = coordinates.into_iter().fold(f32::INFINITY, f32::min) * size as f32;
    let high = coordinates.into_iter().fold(f32::NEG_INFINITY, f32::max) * size as f32;
    if !low.is_finite() || !high.is_finite() {
        return None;
    }

    let first = (low - 0.5).ceil().max(0.0);
    let last = (high - 0.5).floor().min(size as f32 - 1.0);
    let block_size = (size / blocks.max(1)).max(1);
    let block = |texel: f32| (texel as u32 / block_size).min(blocks.saturating_sub(1));
    (first <= last).then(|| (block(first), block(last)))
}
