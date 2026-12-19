//! The look of the menus: the row under the pointer and the open title take a neutral tint instead of the accent, and
//! the rows stand taller than the panels' controls

use egui::accesskit::Role;
use egui::{Color32, Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::theme::Accent;

use crate::{BAKE_RESOLUTION, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_widget};

/// Room for the menu bar, an open menu and the docked panels
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// How far a highlight's edges may lie from the row it fills, in points
const HIGHLIGHT_INSET: f32 = 6.0;

/// The app in `accent` with the File menu open and the pointer on its Save row
fn file_menu_on_save(accent: Accent) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.prefs.accent = accent;
    harness.run_steps(STARTUP_FRAMES);

    click_widget(&mut harness, Role::MenuItem, "File");
    let save = menu_item(&harness, "Save");
    harness.hover_at(save.center());
    harness.run_steps(SETTLE_FRAMES);
    harness
}

fn menu_item(harness: &Harness<'_, TextureCraftApp>, label: &str) -> Rect {
    harness.get_by_role_and_label(Role::MenuItem, label).rect()
}

/// The colours painted over the whole of `widget` and no further than its edges
fn fills(harness: &Harness<'_, TextureCraftApp>, widget: Rect) -> Vec<Color32> {
    fn collect(shape: &Shape, widget: Rect, found: &mut Vec<Color32>) {
        match shape {
            Shape::Rect(rect) if rect.fill.a() > 0 => {
                let covers = rect.rect.expand(HIGHLIGHT_INSET).contains_rect(widget);
                if covers && widget.expand(HIGHLIGHT_INSET).contains_rect(rect.rect) {
                    found.push(rect.fill);
                }
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, widget, found)),
            Shape::PaintChunk(shapes) => shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, &mut found));
    found
}

/// The texts the app paints, each with whether it is set in italics
fn painted_texts(harness: &Harness<'_, TextureCraftApp>) -> Vec<(String, bool)> {
    fn collect(shape: &Shape, found: &mut Vec<(String, bool)>) {
        match shape {
            Shape::Text(text) => {
                let italic = text.galley.job.sections.iter().any(|section| section.format.italics);
                found.push((text.galley.text().to_owned(), italic));
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, found)),
            Shape::PaintChunk(shapes) => shapes.iter().for_each(|clipped| collect(&clipped.shape, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| collect(&clipped.shape, &mut found));
    found
}

/// The painted text reading `text`, and whether it is in italics
fn painted(harness: &Harness<'_, TextureCraftApp>, text: &str) -> Option<bool> {
    painted_texts(harness).into_iter().find(|(shown, _)| shown == text).map(|(_, italic)| italic)
}

/// The app at rest, in English
fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// Opens the view mode list of the first view
fn open_view_modes(harness: &mut Harness<'_, TextureCraftApp>) {
    let at = harness.get_all_by_role_and_label(Role::ComboBox, "View mode").next().expect("a view has a mode").rect().center();
    crate::click_at(harness, at);
}

#[test]
fn menu_headings_read_in_capitals_and_keep_their_name() {
    let mut harness = app();
    click_widget(&mut harness, Role::Button, "Add effect");

    assert!(painted(&harness, "ADD EFFECT").is_some(), "the menu's heading is painted in capitals");
    assert!(painted(&harness, "Add effect").is_none(), "and not as written");
    assert_eq!(harness.query_all_by_role_and_label(Role::Heading, "Add effect").count(), 1, "its accessible name stays as written");
}

#[test]
fn the_view_modes_group_titles_read_in_italics() {
    let mut harness = app();
    open_view_modes(&mut harness);

    assert_eq!(painted(&harness, "Lighting"), Some(true), "a group's title is in italics");
    assert_eq!(painted(&harness, "Base Color").or(painted(&harness, "Base color")), Some(false), "an option is upright");
}

#[test]
fn the_row_under_the_pointer_and_the_open_title_keep_the_accent_out() {
    let copper = file_menu_on_save(Accent::Copper);
    let blue = file_menu_on_save(Accent::Blue);

    for label in ["Save", "File"] {
        let shown = fills(&copper, menu_item(&copper, label));

        assert!(!shown.is_empty(), "{label} is highlighted");
        assert_eq!(shown, fills(&blue, menu_item(&blue, label)), "{label}'s highlight is the same in every accent");
    }
    assert!(fills(&copper, menu_item(&copper, "Save As")).is_empty(), "only the row under the pointer is highlighted");
}

#[test]
fn menu_rows_stand_taller_than_a_panels_buttons() {
    let harness = file_menu_on_save(Accent::default());

    let button = harness.get_by_role_and_label(Role::Button, "Remove layer").rect();
    let row = menu_item(&harness, "Save");
    assert!(row.height() > button.height(), "a menu row {row:?} is taller than a panel's button {button:?}");
}
