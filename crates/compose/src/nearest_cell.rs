//! The cell of a jittered lattice nearest a point, and its edges

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::cell_edge::CellEdge;
use crate::pattern_look::wrapped_run;

/// The lattice cell holding the point nearest a point being drawn
pub(crate) struct NearestCell {
    /// Its lattice position, unwrapped
    pub(crate) lattice: (i32, i32),
    /// Its lattice position brought into the period, which names its random values
    pub(crate) cell: (i32, i32),
    /// From the point being drawn to the cell's point, in cells
    pub(crate) offset: Vec2,
}

impl NearestCell {
    pub(crate) fn find(point: Vec2, seed: u32, period: Option<u32>) -> NearestCell {
        let (column, row) = (point.x.floor() as i32, point.y.floor() as i32);
        let (columns, rows) = (wrapped_run::<3>(column.wrapping_sub(1), period), wrapped_run::<3>(row.wrapping_sub(1), period));
        let mut nearest = NearestCell { lattice: (column, row), cell: (columns[1], rows[1]), offset: Vec2::splat(f32::MAX) };
        for down in -1..=1 {
            for across in -1..=1 {
                let (lattice, cell) = ((column.wrapping_add(across), row.wrapping_add(down)), (columns[(across + 1) as usize], rows[(down + 1) as usize]));
                let offset = cell_point(lattice, cell, seed) - point;
                if offset.length_squared() < nearest.offset.length_squared() {
                    nearest = NearestCell { lattice, cell, offset };
                }
            }
        }
        nearest
    }

    /// The nearest edge of this cell to the point being drawn, where its point and a neighbour's are equally near
    pub(crate) fn edge(&self, point: Vec2, seed: u32, period: Option<u32>) -> CellEdge {
        let (columns, rows) = (wrapped_run::<5>(self.lattice.0.wrapping_sub(2), period), wrapped_run::<5>(self.lattice.1.wrapping_sub(2), period));
        let mut nearest = CellEdge { distance: f32::MAX, cells: [self.cell; 2] };
        for down in -2..=2 {
            for across in -2..=2 {
                let lattice = (self.lattice.0.wrapping_add(across), self.lattice.1.wrapping_add(down));
                if lattice == self.lattice {
                    continue;
                }

                let cell = (columns[(across + 2) as usize], rows[(down + 2) as usize]);
                let offset = cell_point(lattice, cell, seed) - point;
                let between = offset - self.offset;
                if let Some(direction) = between.try_normalize() {
                    let distance = (0.5 * (self.offset + offset)).dot(direction);
                    if distance < nearest.distance {
                        nearest = CellEdge { distance, cells: [self.cell, cell] };
                    }
                }
            }
        }
        nearest
    }
}

/// The jittered point of the lattice cell at `lattice`, anywhere inside it; `cell` is `lattice` brought into the period, which names its random values
pub(crate) fn cell_point(lattice: (i32, i32), cell: (i32, i32), seed: u32) -> Vec2 {
    Vec2::new(lattice.0 as f32 + noise::cell_hash(cell.0, cell.1, 0, seed), lattice.1 as f32 + noise::cell_hash(cell.0, cell.1, 1, seed))
}
