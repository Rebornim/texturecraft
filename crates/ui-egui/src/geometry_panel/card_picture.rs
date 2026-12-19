use std::any::Any;
use std::sync::Arc;

use craft::host::queue::Cancel;
use craft::ui::primitives::ContentPainterCx;
use craft::ui::primitives::textures::{LoadedPicture, Revision, ThumbRender, ThumbRequest, ThumbSource};
use craft::ui::style::rgba_color;
use egui::{Color32, ColorImage};
use texturecraft_engine::core::GeometryMask;
use texturecraft_engine::core::project::TileGrid;
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::geom::{Mesh, SubMesh, UvGBuffer};

use super::geometry_pictures::PictureKey;

/// Pictures are drawn this many times larger and averaged down, which smooths their edges
const SUPERSAMPLING: u32 = 2;
/// The empty edge round a tile's layout and round the model, as a share of the picture
const TILE_MARGIN: f32 = 0.04;
const MODEL_MARGIN: f32 = 0.07;
/// A tile with more triangles than this shows no wireframe: its lines would fill the picture
const MAX_WIRE_TRIANGLES: usize = 20_000;
const WIRE_WIDTH_POINTS: f32 = 0.75;
/// How far a picture's ink moves from the background to the text colour
const ISLAND_STRENGTH: f32 = 0.35;
const WIRE_STRENGTH: f32 = 0.6;
const PART_STRENGTH: f32 = 0.9;
const REST_STRENGTH: f32 = 0.16;
/// What is left of the ink where the layer is hidden
const HIDDEN_SHARE: f32 = 0.35;
/// The model is seen from the front left and a little above, lit from the upper left
const YAW_RADIANS: f32 = 0.6;
const PITCH_RADIANS: f32 = 0.45;
const LIGHT: Vec3 = Vec3::new(-0.4, 0.6, 0.7);
const AMBIENT: f32 = 0.35;

/// What a card shows a picture of
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PictureSubject {
    Tile(u32),
    Part(String),
}

/// The theme colours of a picture
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct PictureColors {
    background: Color32,
    muted: Color32,
    text: Color32,
}

impl PictureColors {
    pub(super) fn of(cx: &ContentPainterCx<'_>) -> Self {
        let style = cx.style_cx();
        let colors = &style.tokens.color;
        PictureColors { background: rgba_color(colors.surface.sunken), muted: rgba_color(colors.text.muted), text: rgba_color(colors.text.normal) }
    }
}

/// Makes a card's picture: a UV tile's layout, or a mesh part lit on the rest of the model
#[derive(Clone)]
pub(super) struct CardPicture {
    pub(super) mesh: Arc<Mesh>,
    /// The material of the layer's texture set
    pub(super) material: usize,
    /// The set's tile grid, and how much of its block the tile's layout fills
    pub(super) grid: Option<TileGrid>,
    pub(super) tile_scale: f32,
    pub(super) colors: PictureColors,
}

impl ThumbSource<PictureKey> for CardPicture {
    fn revision_guard(&self, _: &PictureKey, _: &ThumbRequest) -> Option<Arc<dyn Any + Send + Sync>> {
        Some(Arc::new(Arc::downgrade(&self.mesh)))
    }

    fn revision(&self, _: &PictureKey, request: &ThumbRequest) -> Revision {
        let grid = self.grid.map(|grid| [grid.col, grid.row, grid.cols, grid.rows]);
        Revision::of(&(Arc::as_ptr(&self.mesh) as usize, self.material, grid, self.tile_scale.to_bits(), self.colors, request.pixels_per_point.to_bits()))
    }

    fn render(&self, key: &PictureKey, request: &ThumbRequest) -> ThumbRender {
        let (picture, subject, shown) = (self.clone(), key.subject.clone(), key.shown);
        let (side, pixels_per_point) = (request.side.max(1), request.pixels_per_point);
        ThumbRender::Later(Box::new(move |cancel: &Cancel| {
            let drawn = match &subject {
                PictureSubject::Tile(tile) => picture.tile(*tile, shown, side, pixels_per_point, cancel),
                PictureSubject::Part(part) => picture.part(part, shown, side, cancel),
            };
            Ok(drawn.map_or(LoadedPicture::Blank, LoadedPicture::Image))
        }))
    }
}

impl CardPicture {
    /// The layout of `tile`: its islands and their edges
    fn tile(&self, tile: u32, shown: bool, side: u32, pixels_per_point: f32, cancel: &Cancel) -> Option<ColorImage> {
        // A set without UV tiles has its whole layout in one tile
        let grid = GeometryMask::block_grid(self.grid);
        let origin = Vec2::new((tile.saturating_sub(1001) % 10) as f32, -((tile.saturating_sub(1001) / 10) as f32));
        let local = |uv: &Vec2| (Vec2::from(grid.from_atlas(uv.to_array())) - origin) / self.tile_scale.max(f32::EPSILON);
        let uvs: Vec<Vec2> = self.mesh.uvs.iter().map(local).collect();
        if cancel.is_cancelled() {
            return None;
        }

        let in_tile = |corners: [usize; 3]| {
            let [Some(a), Some(b), Some(c)] = corners.map(|corner| uvs.get(corner)) else { return false };
            let (low, high) = (a.min(*b).min(*c), a.max(*b).max(*c));
            low.max_element() < 1.0 && high.min_element() > 0.0
        };
        let triangles: Vec<usize> = self.mesh.triangles_of(self.material).filter(|triangle| self.mesh.tri(*triangle).is_some_and(in_tile)).collect();
        let layout = flat_mesh(&self.mesh, &triangles, uvs.iter().map(|uv| place(*uv, TILE_MARGIN)).collect());
        let size = side.checked_mul(SUPERSAMPLING)?;
        let covered = UvGBuffer::try_new(&layout, 0, size, size).ok()?;
        if cancel.is_cancelled() {
            return None;
        }

        let strength = if shown { 1.0 } else { HIDDEN_SHARE };
        let island = self.colors.background.lerp_to_gamma(self.colors.muted, ISLAND_STRENGTH * strength);
        let wire = self.colors.background.lerp_to_gamma(self.colors.text, WIRE_STRENGTH * strength);
        let mut pixels: Vec<Color32> = (0..covered.tri.len()).map(|texel| if covered.covered(texel) { island } else { self.colors.background }).collect();
        if triangles.len() <= MAX_WIRE_TRIANGLES {
            let width = (WIRE_WIDTH_POINTS * pixels_per_point * SUPERSAMPLING as f32).round().max(1.0) as i64;
            for (from, to) in layout.wire_edges().into_iter().flatten() {
                let (Some(from), Some(to)) = (layout.uvs.get(from as usize), layout.uvs.get(to as usize)) else { continue };
                draw_line(&mut pixels, size, [*from * size as f32, *to * size as f32], width, wire);
            }
        }
        Some(averaged(&pixels, side))
    }

    /// `part` lit on the rest of the model
    fn part(&self, part: &str, shown: bool, side: u32, cancel: &Cancel) -> Option<ColorImage> {
        let mesh = &*self.mesh;
        let points: Vec<Vec3> = mesh.positions.iter().map(|point| turned(*point)).collect();
        let low = points.iter().copied().fold(Vec3::splat(f32::MAX), Vec3::min);
        let high = points.iter().copied().fold(Vec3::splat(f32::MIN), Vec3::max);
        let (middle, extent) = ((low + high) / 2.0, (high - low).truncate().max_element().max(f32::EPSILON));
        let on_picture = |point: &Vec3| place(Vec2::new(0.5 + (point.x - middle.x) / extent, 0.5 - (point.y - middle.y) / extent), MODEL_MARGIN);
        if cancel.is_cancelled() {
            return None;
        }

        let of_part = |submesh: &&SubMesh| submesh.material == self.material && submesh.name == part;
        let ranges: Vec<(u32, u32)> =
            mesh.submeshes.iter().filter(of_part).map(|submesh| (submesh.start, submesh.start.saturating_add(submesh.count))).collect();
        let light = LIGHT.normalize();
        let mut faces: Vec<(f32, usize, Color32)> = (0..mesh.triangle_count())
            .filter_map(|triangle| {
                let corners = mesh.tri(triangle)?;
                let normal = corners.iter().filter_map(|corner| mesh.normals.get(*corner)).map(|normal| turned(*normal)).sum::<Vec3>().normalize_or_zero();
                if normal.z <= 0.0 {
                    return None;
                }

                let depth: f32 = corners.iter().filter_map(|corner| points.get(*corner)).map(|point| point.z).sum();
                let first = u32::try_from(triangle * 3).ok()?;
                let strength = match (ranges.iter().any(|(start, end)| (*start..*end).contains(&first)), shown) {
                    (true, true) => PART_STRENGTH,
                    (true, false) => PART_STRENGTH * HIDDEN_SHARE,
                    (false, _) => REST_STRENGTH,
                };
                let lit = AMBIENT + (1.0 - AMBIENT) * normal.dot(light).max(0.0);
                Some((depth, triangle, self.colors.background.lerp_to_gamma(self.colors.text, strength * lit)))
            })
            .collect();
        // The rasterizer keeps a texel's last triangle, so the nearest goes last
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        if cancel.is_cancelled() {
            return None;
        }

        let order: Vec<usize> = faces.iter().map(|(_, triangle, _)| *triangle).collect();
        let projected = flat_mesh(mesh, &order, points.iter().map(on_picture).collect());
        let size = side.checked_mul(SUPERSAMPLING)?;
        let covered = UvGBuffer::try_new(&projected, 0, size, size).ok()?;
        let pixels: Vec<Color32> = covered.tri.iter().map(|face| faces.get(*face as usize).map_or(self.colors.background, |(_, _, color)| *color)).collect();
        Some(averaged(&pixels, side))
    }
}

/// The triangles `order` of `mesh` with `uvs` for their vertices, all in material 0
fn flat_mesh(mesh: &Mesh, order: &[usize], uvs: Vec<Vec2>) -> Mesh {
    let indices: Vec<u32> = order.iter().filter_map(|triangle| mesh.indices.get(triangle * 3..triangle * 3 + 3)).flatten().copied().collect();
    let diagonals =
        if mesh.diagonals.is_empty() { Vec::new() } else { order.iter().map(|triangle| mesh.diagonals.get(*triangle).copied().unwrap_or(0)).collect() };
    let submeshes = vec![SubMesh { name: String::new(), material: 0, start: 0, count: indices.len() as u32 }];
    Mesh { uvs, indices, diagonals, submeshes, materials: vec![String::new()], ..Mesh::default() }
}

/// `point` of the unit square inside an edge of `margin`
fn place(point: Vec2, margin: f32) -> Vec2 {
    point * (1.0 - 2.0 * margin) + Vec2::splat(margin)
}

/// `vector` as the pictures' camera sees it: x to the right, y up, z towards the viewer
fn turned(vector: Vec3) -> Vec3 {
    let (sin_yaw, cos_yaw) = YAW_RADIANS.sin_cos();
    let (sin_pitch, cos_pitch) = PITCH_RADIANS.sin_cos();
    let (x, z) = (vector.x * cos_yaw - vector.z * sin_yaw, vector.x * sin_yaw + vector.z * cos_yaw);
    Vec3::new(x, vector.y * cos_pitch - z * sin_pitch, vector.y * sin_pitch + z * cos_pitch)
}

/// Draws a line `width` pixels wide on a picture `size` pixels wide and high
fn draw_line(pixels: &mut [Color32], size: u32, [from, to]: [Vec2; 2], width: i64, color: Color32) {
    if !(from.is_finite() && to.is_finite()) {
        return;
    }

    // An edge that leaves the tile is drawn no further than the picture could need
    let steps = (to - from).abs().max_element().ceil().clamp(1.0, 4.0 * size as f32) as u32;
    for step in 0..=steps {
        let at = from.lerp(to, step as f32 / steps as f32);
        let (left, top) = ((at.x - width as f32 / 2.0).round() as i64, (at.y - width as f32 / 2.0).round() as i64);
        for y in top..top.saturating_add(width) {
            for x in left..left.saturating_add(width) {
                let inside = (0..i64::from(size)).contains(&x) && (0..i64::from(size)).contains(&y);
                if inside && let Some(pixel) = pixels.get_mut((y * i64::from(size) + x) as usize) {
                    *pixel = color;
                }
            }
        }
    }
}

/// `pixels`, [`SUPERSAMPLING`] times `side` wide and high, averaged down to `side`
fn averaged(pixels: &[Color32], side: u32) -> ColorImage {
    let (side, factor) = (side as usize, SUPERSAMPLING as usize);
    let average = |index: usize| {
        let (left, top) = (index % side * factor, index / side * factor);
        let mut sums = [0u32; 3];
        for y in top..top + factor {
            for pixel in pixels.get(y * side * factor + left..).unwrap_or_default().iter().take(factor) {
                for (sum, value) in sums.iter_mut().zip([pixel.r(), pixel.g(), pixel.b()]) {
                    *sum += u32::from(value);
                }
            }
        }
        let [red, green, blue] = sums.map(|sum| (sum / (SUPERSAMPLING * SUPERSAMPLING)) as u8);
        Color32::from_rgb(red, green, blue)
    };
    ColorImage::new([side, side], (0..side * side).map(average).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: u32 = 64;

    /// A plane on UV tile 1001 and one beside it on 1002, each its own part
    fn picture() -> CardPicture {
        let mut mesh = texturecraft_engine::geom::primitives::udim_plane();
        assert_eq!(mesh.submeshes.len(), 2);
        for (submesh, name) in mesh.submeshes.iter_mut().zip(["Left", "Right"]) {
            submesh.name = name.into();
            submesh.material = 0;
        }
        let grid = TileGrid::of(&[1001, 1002]);
        let session = texturecraft_engine::Session::new_project("Tiles", mesh, "builtin:udim_plane", None, 128).unwrap();
        assert_eq!(session.doc.project.texture_sets[0].uv_tiles, [1001, 1002], "the mesh is in the atlas");
        let colors = PictureColors { background: Color32::BLACK, muted: Color32::GRAY, text: Color32::WHITE };
        CardPicture { mesh: session.mesh.clone(), material: 0, grid, tile_scale: 1.0, colors }
    }

    /// The summed brightness of a picture
    fn ink(image: &ColorImage) -> u64 {
        image.pixels.iter().map(|pixel| u64::from(pixel.r())).sum()
    }

    #[test]
    fn a_tile_picture_shows_its_own_layout_and_fades_where_hidden() {
        let picture = picture();
        let tile = |tile, shown| picture.tile(tile, shown, SIDE, 1.0, &Cancel::new()).unwrap();

        assert!(ink(&tile(1001, true)) > ink(&tile(1001, false)));
        assert!(ink(&tile(1001, false)) > 0, "a hidden tile is still recognisable");
        assert!(ink(&tile(1002, true)) > 0);
        assert_eq!(ink(&tile(1003, true)), 0, "nothing lies on this tile");
    }

    #[test]
    fn a_part_picture_lights_its_own_part() {
        let picture = picture();
        let part = |part, shown| picture.part(part, shown, SIDE, &Cancel::new()).unwrap();

        let (left, right) = (part("Left", true), part("Right", true));
        assert_ne!(left.pixels, right.pixels);
        assert!(ink(&left) > ink(&part("Left", false)));
        assert!(ink(&part("Left", false)) > 0);
    }

    #[test]
    fn a_broken_mesh_draws_without_a_crash() {
        let mut picture = picture();
        let mesh = Arc::make_mut(&mut picture.mesh);
        mesh.positions[0] = Vec3::splat(f32::NAN);
        mesh.uvs[0] = Vec2::splat(f32::INFINITY);
        mesh.normals.clear();
        mesh.indices[1] = u32::MAX;

        assert!(picture.tile(1001, true, SIDE, 1.0, &Cancel::new()).is_some());
        assert!(picture.part("Left", true, SIDE, &Cancel::new()).is_some());
    }
}
