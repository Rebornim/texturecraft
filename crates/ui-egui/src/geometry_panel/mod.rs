//! The Geometry mask tool's Properties page: what the selected layer is limited by, and a picture card per UV tile or
//! mesh part that shows or hides the layer there

mod card_picture;
mod geometry_card;
mod geometry_limit;
mod geometry_pictures;
mod layer_geometry;

use std::sync::Arc;

use craft::behavior::IconId;
use craft::ui::buttons::{ActiveLook, IconButton};
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::primitives::ContentPainterCx;
use craft::ui::runtime::env::with_env;
use craft::ui::sections::{HeaderStrength, Section};
use egui::{Rect, Ui, vec2};
use serde_json::{Value, json};
use texturecraft_engine::Tool;

pub use geometry_limit::GeometryLimit;
pub use geometry_pictures::GeometryPictures;
pub(crate) use layer_geometry::LayerGeometry;

use self::card_picture::{CardPicture, PictureColors, PictureSubject};
use self::geometry_card::GeometryCard;
use self::geometry_pictures::PictureKey;
use crate::TextureCraftApp;
use crate::i18n::{tr, trf};

const COLUMNS: usize = 3;
const CARD_GAP_POINTS: f32 = 6.0;
const CARD_PADDING_POINTS: f32 = 6.0;
const NAME_HEIGHT_POINTS: f32 = 24.0;

/// One UV tile or mesh part: its name, whether the layer shows there, and what a click sets the geometry mask to
struct Card {
    name: String,
    subject: PictureSubject,
    shown: bool,
    enabled: bool,
    switched: Value,
}

/// The selected layer's geometry while the Geometry mask tool is on, whatever the layer's kind; `None` without a layer
pub(crate) fn tool_geometry(app: &TextureCraftApp) -> Option<LayerGeometry> {
    if !page_shown(app) {
        return None;
    }

    let layer = app.session.doc.project.layers.get(&app.session.selected_layer()?)?;
    Some(LayerGeometry::of(&app.session, layer))
}

/// Whether Properties shows the Geometry mask tool's page
pub(crate) fn page_shown(app: &TextureCraftApp) -> bool {
    app.session.project_open && app.session.tool.tool == Tool::GeometryMask && app.session.selected_layer().is_some()
}

/// Whether the tool works on UV tiles, which are chosen in Properties: a click in a view then does nothing
pub(crate) fn chooses_tiles(app: &TextureCraftApp) -> bool {
    tool_geometry(app).is_some_and(|geometry| geometry.limit(app.ui.geometry_limit) == GeometryLimit::UvTiles)
}

/// Sets the geometry mask of layer `layer`, as one undo step
pub(crate) fn set_mask(app: &mut TextureCraftApp, layer: u64, mask: Value) {
    app.run("layer.set", json!({"layer": layer, "geometryMask": mask}));
}

/// The page: the switch between UV tiles and mesh parts, how many show the layer, and their cards
pub(crate) fn page(app: &mut TextureCraftApp, ui: &mut Ui) {
    let Some(geometry) = tool_geometry(app) else { return };
    let limit = geometry.limit(app.ui.geometry_limit);
    let mut reset = false;
    let mut chosen = None;
    let mut picked = None;

    Section::fixed(tr("Geometry mask"))
        .strength(HeaderStrength::Band)
        .controls(|ui, _| {
            let label = tr("Show everywhere");
            reset |= IconButton::new(IconId::new("reset")).label(label).tooltip(label).enabled(geometry.mask.is_some()).show(ui).clicked();
        })
        .show(ui, |ui, _| {
            if geometry.offers_tiles() {
                chosen = limit_switch(ui, limit);
            }

            let cards = cards(&geometry, limit);
            let shown = cards.iter().filter(|card| card.shown).count();
            Text::new(trf("Shown on {shown} of {count}", &[("shown", &shown), ("count", &cards.len())])).shade(Shade::Muted).show(ui);
            picked = card_grid(app, ui, &geometry, &cards);
        });

    if let Some(chosen) = chosen {
        app.ui.geometry_limit = chosen;
    }
    // A mask of the other kind does not carry over: the layer shows everywhere until something is unticked
    if reset || chosen.is_some() && geometry.mask.is_some() {
        set_mask(app, geometry.layer, Value::Null);
    } else if let Some(mask) = picked {
        set_mask(app, geometry.layer, mask);
    }
}

/// The switch between UV tiles and mesh parts; the side picked this pass
fn limit_switch(ui: &mut Ui, limit: GeometryLimit) -> Option<GeometryLimit> {
    let entries = [Entry::new(GeometryLimit::UvTiles, tr("UV tiles")), Entry::new(GeometryLimit::MeshParts, tr("Mesh parts"))];
    with_env(
        ui,
        |set| {
            set.values.set(ActiveLook::Control);
        },
        |ui| Segmented::new(tr("Limit by"), Bind::given(limit), &entries).sizing(Sizing::FillWidth).show(ui).value().copied(),
    )
    .filter(|picked| *picked != limit)
}

/// The cards of the UV tiles or the mesh parts
fn cards(geometry: &LayerGeometry, limit: GeometryLimit) -> Vec<Card> {
    let tile = |tile: &u32| Card {
        name: tile.to_string(),
        subject: PictureSubject::Tile(*tile),
        shown: geometry.tile_shown(*tile),
        enabled: geometry.tiled,
        switched: geometry.with_tile_switched(*tile),
    };
    let part = |part: &String| Card {
        name: part.clone(),
        subject: PictureSubject::Part(part.clone()),
        shown: geometry.part_shown(part),
        enabled: true,
        switched: geometry.with_part_switched(part),
    };
    match limit {
        GeometryLimit::UvTiles => geometry.tiles.iter().map(tile).collect(),
        GeometryLimit::MeshParts => geometry.parts.iter().map(part).collect(),
    }
}

/// The cards in rows of [`COLUMNS`]; the mask of the card switched this pass
fn card_grid(app: &TextureCraftApp, ui: &mut Ui, geometry: &LayerGeometry, cards: &[Card]) -> Option<Value> {
    let width = ((ui.available_width() - CARD_GAP_POINTS * (COLUMNS - 1) as f32) / COLUMNS as f32).floor().max(NAME_HEIGHT_POINTS);
    let size = vec2(width, width + NAME_HEIGHT_POINTS - CARD_PADDING_POINTS);
    let rows = cards.len().div_ceil(COLUMNS) as f32;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows * (size.y + CARD_GAP_POINTS)), egui::Sense::hover());

    let mut switched = None;
    for (index, card) in cards.iter().enumerate() {
        let cell = vec2((index % COLUMNS) as f32 * (size.x + CARD_GAP_POINTS), (index / COLUMNS) as f32 * (size.y + CARD_GAP_POINTS));
        let rect = Rect::from_min_size(area.min + cell, size);
        let picture = card_picture(app, geometry, card);
        let on_card = GeometryCard::new(card.shown, CARD_PADDING_POINTS, picture).id_salt(("geometry_card", index)).enabled(card.enabled).show_at(ui, rect);

        let mut name = rect.shrink2(vec2(CARD_PADDING_POINTS, 0.0));
        name.min.y = rect.bottom() - NAME_HEIGHT_POINTS;
        let ticked = Checkbox::new(Bind::given(card.shown))
            .label(card.name.clone())
            .id_salt(("geometry_check", index))
            .enabled(card.enabled)
            .show_at(ui, name);
        if on_card.clicked() || ticked.value().is_some() {
            switched = Some(card.switched.clone());
        }
    }
    switched
}

/// Paints the picture of `card`, drawn in the background the first time it is in view
fn card_picture(app: &TextureCraftApp, geometry: &LayerGeometry, card: &Card) -> impl Fn(&ContentPainterCx<'_>, Rect) + 'static {
    let session = &app.session;
    let set = session.doc.project.texture_sets.get(geometry.texture_set);
    let tile_scale = match (&card.subject, set) {
        (PictureSubject::Tile(tile), Some(set)) => set.tile_scale(*tile),
        _ => 1.0,
    };
    let (mesh, material, grid) = (Arc::clone(&session.mesh), set.map_or(0, |set| set.material), set.and_then(|set| set.tile_grid()));
    let thumbnails = app.geometry_pictures.thumbnails.clone();
    let key = PictureKey { mesh: session.mesh_id, texture_set: geometry.texture_set, subject: card.subject.clone(), shown: card.shown };
    move |cx, rect| {
        if cx.painter.clip_rect().intersects(rect) {
            let picture = CardPicture { mesh: Arc::clone(&mesh), material, grid, tile_scale, colors: PictureColors::of(cx) };
            thumbnails.paint_cell(cx, rect, &picture, &key, None);
        }
    }
}
