//! Mock: the Geometry mask tool's own Properties page, one picture card per UV tile or mesh part

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};
use serde_json::json;
use texturecraft_engine::core::project::TileGrid;
use texturecraft_engine::geom::Mesh;
use texturecraft_engine::geom::glam::Vec3;

use crate::TextureCraftApp;
use crate::geometry_tiles::{self, LimitBy};
use crate::i18n::{tr, trf};
use crate::property_sheet::{PropertySheet, TEXT_SIZE, paint_check};
use crate::theme::{Tokens, lerp_color};

const COLUMNS: usize = 3;
const CARD_GAP: f32 = 6.0;
const CARD_PADDING: f32 = 6.0;
const NAME_HEIGHT: f32 = 24.0;
const CHECK_SIZE: f32 = 13.0;
const CARD_RADIUS: u8 = 6;

/// One tile or part: its name, whether the layer shows on it, and its picture
struct Card<'a> {
    name: String,
    shown: bool,
    picture: Box<dyn Fn(&Painter, Rect, &Tokens, bool) + 'a>,
}

pub(crate) fn panel(app: &mut TextureCraftApp, ui: &mut Ui) {
    let Some(layer) = app.session.selected_layer().and_then(|id| app.session.doc.project.layers.get(&id).cloned()) else { return };
    let ts = app.session.doc.project.locate(layer.id).map_or(app.session.ts(), |(ts, _, _)| ts);
    let tiles = geometry_tiles::tiles(app, ts);
    let parts = texturecraft_engine::set_cmds::parts(&app.session, ts);
    let by_tiles = tiles.is_some() && geometry_tiles::limit_by(layer.id.0) == LimitBy::UvTiles;
    let limited = if by_tiles { geometry_tiles::limited(layer.id.0) } else { layer.geometry_mask.is_some() };
    let mesh = app.session.mesh.clone();
    let mesh: &Mesh = &mesh;
    let grid = app.session.doc.project.texture_sets.get(ts).and_then(|set| set.tile_grid());

    PropertySheet::show(ui, "geometry_mask_sheet", |sheet| {
        if sheet.section_reset(tr("Geometry mask"), limited) {
            geometry_tiles::show_all(layer.id.0);
            app.run("layer.set", json!({"layer": layer.id.0, "geometryMask": null}));
        }
        if tiles.is_some()
            && let Some(index) = sheet.wide_switch(&[tr("UV tiles"), tr("Mesh parts")], usize::from(!by_tiles), &[], &[])
        {
            geometry_tiles::set_limit_by(layer.id.0, if index == 0 { LimitBy::UvTiles } else { LimitBy::MeshParts });
        }

        let cards: Vec<Card<'_>> = if by_tiles {
            let tiles = tiles.as_deref().unwrap_or_default();
            tiles
                .iter()
                .enumerate()
                .map(|(index, tile)| Card {
                    name: tile.to_string(),
                    shown: geometry_tiles::shown(layer.id.0, index),
                    picture: Box::new(move |painter, rect, tokens, on| tile_picture(painter, rect, tokens, mesh, grid, *tile, on)),
                })
                .collect()
        } else {
            parts
                .iter()
                .map(|part| Card {
                    name: part.clone(),
                    shown: layer.geometry_mask.as_ref().is_none_or(|mask| mask.contains(part)),
                    picture: Box::new(move |painter, rect, tokens, on| part_picture(painter, rect, tokens, mesh, part, on)),
                })
                .collect()
        };

        sheet.space(CARD_GAP);
        let shown = cards.iter().filter(|card| card.shown).count();
        sheet.caption(&trf("Shown on {shown} of {count}", &[("shown", &shown), ("count", &cards.len())]));
        sheet.space(CARD_GAP);
        let clicked = sheet.embed(|ui| card_grid(ui, &cards));

        if let Some(index) = clicked {
            if by_tiles {
                geometry_tiles::toggle(layer.id.0, index);
            } else {
                let mask: Vec<&String> = parts.iter().enumerate().filter(|(at, _)| cards[*at].shown != (*at == index)).map(|(_, part)| part).collect();
                app.run("layer.set", json!({"layer": layer.id.0, "geometryMask": mask}));
            }
        }
    });
}

/// The cards in rows of [`COLUMNS`]; returns the one clicked
fn card_grid(ui: &mut Ui, cards: &[Card<'_>]) -> Option<usize> {
    let tokens = Tokens::get(ui.ctx());
    let width = ((ui.available_width() - CARD_GAP * (COLUMNS - 1) as f32) / COLUMNS as f32).floor();
    let size = vec2(width, width + NAME_HEIGHT - CARD_PADDING);
    let rows = cards.len().div_ceil(COLUMNS);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (size.y + CARD_GAP)), Sense::hover());

    let mut clicked = None;
    for (index, card) in cards.iter().enumerate() {
        let cell = vec2((index % COLUMNS) as f32 * (size.x + CARD_GAP), (index / COLUMNS) as f32 * (size.y + CARD_GAP));
        let rect = Rect::from_min_size(area.min + cell, size);
        let response = ui.interact(rect, ui.id().with(("geometry_card", index)), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, card.shown, &card.name));
        if response.clicked() {
            clicked = Some(index);
        }

        let painter = ui.painter().with_clip_rect(rect);
        let border = if response.hovered() { tokens.button_border } else { tokens.separator };
        let fill = if card.shown { tokens.row } else { tokens.panel };
        painter.rect(rect, CornerRadius::same(CARD_RADIUS), fill, Stroke::new(1.0, border), StrokeKind::Inside);

        let side = width - 2.0 * CARD_PADDING;
        (card.picture)(&painter, Rect::from_min_size(rect.min + vec2(CARD_PADDING, CARD_PADDING), vec2(side, side)), &tokens, card.shown);

        let center_y = rect.bottom() - NAME_HEIGHT / 2.0;
        let check = Rect::from_center_size(pos2(rect.left() + CARD_PADDING + CHECK_SIZE / 2.0, center_y), vec2(CHECK_SIZE, CHECK_SIZE));
        paint_check(&painter, &tokens, check, Some(card.shown), response.hovered());
        let text = if card.shown { tokens.text } else { tokens.text_dim };
        painter.text(pos2(check.right() + CARD_PADDING, center_y), Align2::LEFT_CENTER, &card.name, FontId::proportional(TEXT_SIZE), text);
        if response.has_focus() {
            painter.rect_stroke(rect, CornerRadius::same(CARD_RADIUS), Stroke::new(1.0, tokens.text_strong), StrokeKind::Inside);
        }
    }
    clicked
}

/// The tile's UV layout
fn tile_picture(painter: &Painter, rect: Rect, tokens: &Tokens, mesh: &Mesh, grid: Option<TileGrid>, tile: u32, on: bool) {
    painter.rect_filled(rect, CornerRadius::same(2), tokens.field);
    let Some(grid) = grid else { return };
    let origin = pos2(((tile - 1001) % 10) as f32, -(((tile - 1001) / 10) as f32));
    let inner = rect.shrink(3.0);
    let local = |vertex: u32| {
        let uv = grid.from_atlas(mesh.uvs[vertex as usize].to_array());
        pos2(uv[0], uv[1]) - origin
    };
    let at = |vertex: u32| inner.min + local(vertex) * inner.size();
    let inside = |vertex: &u32| {
        let uv = local(*vertex);
        (-0.001..=1.001).contains(&uv.x) && (-0.001..=1.001).contains(&uv.y)
    };
    let triangles: Vec<&[u32]> = mesh.indices.chunks_exact(3).filter(|triangle| triangle.iter().all(inside)).collect();
    let used: std::collections::HashSet<u32> = triangles.iter().flat_map(|triangle| triangle.iter().copied()).collect();

    let strength = if on { 1.0 } else { 0.35 };
    let island = lerp_color(tokens.field, tokens.text_dim, 0.35 * strength);
    let mut fill = egui::Mesh::default();
    for triangle in triangles {
        push_triangle(&mut fill, [at(triangle[0]), at(triangle[1]), at(triangle[2])], island);
    }
    painter.add(fill);

    let line = Stroke::new(0.75, lerp_color(tokens.field, tokens.text, 0.6 * strength));
    for (from, to) in mesh.wire_edges().into_iter().flatten().filter(|(from, to)| used.contains(from) && used.contains(to)) {
        painter.line_segment([at(from), at(to)], line);
    }
}

/// The part lit on the rest of the model, seen from the front left
fn part_picture(painter: &Painter, rect: Rect, tokens: &Tokens, mesh: &Mesh, part: &str, on: bool) {
    painter.rect_filled(rect, CornerRadius::same(2), tokens.field);
    let view = |point: Vec3| {
        let (sin_yaw, cos_yaw) = 0.6f32.sin_cos();
        let (sin_pitch, cos_pitch) = 0.45f32.sin_cos();
        let turned = Vec3::new(point.x * cos_yaw - point.z * sin_yaw, point.y, point.x * sin_yaw + point.z * cos_yaw);
        Vec3::new(turned.x, turned.y * cos_pitch - turned.z * sin_pitch, turned.y * sin_pitch + turned.z * cos_pitch)
    };
    let points: Vec<Vec3> = mesh.positions.iter().map(|point| view(*point)).collect();
    let low = points.iter().copied().fold(Vec3::splat(f32::MAX), Vec3::min);
    let high = points.iter().copied().fold(Vec3::splat(f32::MIN), Vec3::max);
    let inner = rect.shrink(5.0);
    let scale = inner.width() / (high - low).truncate().max_element().max(f32::EPSILON);
    let middle = (low + high) / 2.0;
    let at = |point: Vec3| pos2(inner.center().x + (point.x - middle.x) * scale, inner.center().y - (point.y - middle.y) * scale);

    let range = mesh.submeshes.iter().find(|submesh| submesh.name == part).map_or(0..0, |submesh| submesh.start..submesh.start + submesh.count);
    let mut faces: Vec<(f32, [Pos2; 3], Color32)> = Vec::new();
    for (index, triangle) in mesh.indices.chunks_exact(3).enumerate() {
        let corners = [0, 1, 2].map(|corner| points[triangle[corner] as usize]);
        let normal = triangle.iter().map(|vertex| view(mesh.normals[*vertex as usize])).sum::<Vec3>().normalize_or_zero();
        if normal.z <= 0.0 {
            continue;
        }
        let light = 0.35 + 0.65 * normal.dot(Vec3::new(-0.4, 0.6, 0.7).normalize()).max(0.0);
        let strength = match (range.contains(&(index as u32 * 3)), on) {
            (true, true) => 0.9 * light,
            (true, false) => 0.35 * light,
            (false, _) => 0.16 * light,
        };
        let depth = corners.iter().map(|corner| corner.z).sum();
        faces.push((depth, corners.map(at), lerp_color(tokens.field, tokens.text, strength)));
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut shape = egui::Mesh::default();
    for (_, corners, color) in faces {
        push_triangle(&mut shape, corners, color);
    }
    painter.add(shape);
}

fn push_triangle(mesh: &mut egui::Mesh, corners: [Pos2; 3], color: Color32) {
    let first = mesh.vertices.len() as u32;
    for corner in corners {
        mesh.colored_vertex(corner, color);
    }
    mesh.add_triangle(first, first + 1, first + 2);
}
