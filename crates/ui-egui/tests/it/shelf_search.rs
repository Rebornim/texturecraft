//! The Assets panel when nothing matches its query: "No results" and a Reset query button that shows every asset again

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;

/// The Textures type's position in the shelf's type row (its table is crate-private)
const TEXTURES_TYPE: usize = 6;

fn shelf() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.run_steps(4);
    harness
}

/// Clicks the empty list's Reset query button: the one right under "No results" (the bottom bar has an icon button of that name too)
fn click_empty_list_reset(harness: &mut Harness<'_, TextureCraftApp>) {
    let message = harness.get_by_label("No results").rect();
    harness
        .query_all_by_role_and_label(egui::Role::Button, "Reset query")
        .filter(|node| node.rect().top() >= message.bottom())
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("a Reset query button under No results")
        .click();
    harness.run_steps(3);
}

/// A part of the query that can leave nothing listed: its name, and how it is set
type Narrowing = (&'static str, fn(&mut TextureCraftApp));

#[test]
fn no_results_shows_reset_and_reset_clears_every_part() {
    let narrowings: [Narrowing; 3] = [
        ("search", |app| app.ui.shelf_filter = "zzqx no such asset".into()),
        ("folder", |app| app.ui.shelf_path = vec!["starter".into(), "Brushes".into()]),
        ("favorites", |app| app.ui.shelf_favorites_only = true),
    ];
    for (part, narrow) in narrowings {
        let mut harness = shelf();
        assert!(harness.query_by_label("No results").is_none(), "{part}: the whole shelf lists assets");

        let app = harness.state_mut();
        narrow(app);
        app.ui.shelf_tab = TEXTURES_TYPE;
        harness.run_steps(3);

        assert!(harness.query_by_label("No results").is_some(), "{part}: an empty list says so");

        click_empty_list_reset(&mut harness);

        let ui = &harness.state().ui;
        assert!(
            ui.shelf_filter.is_empty() && ui.shelf_path.is_empty() && !ui.shelf_favorites_only,
            "{part}: Reset query clears the search, folder and Favorites"
        );
        assert_ne!(ui.shelf_tab, TEXTURES_TYPE, "{part}: Reset query shows every type again");
        assert!(harness.query_by_label("No results").is_none(), "{part}: the assets are listed again");
    }
}
