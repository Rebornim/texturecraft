//! Trial: pictures of bulk jobs in TextureCraft for the agent pointer's effect demo. Each scene is built with real
//! commands in a fresh window (no agent, no pointer), pictured before, while its layers are selected and after the
//! real command ran, with the screen places of its layer rows, texture sets and controls. TextureCraft is unchanged.
//!
//! `bulk_scenes <out> [scene]` writes `<scene>-<shot>.jpg` and `<scene>.json` for every scene, and `index.json`.
use std::path::{Path, PathBuf};

use craft_ui::runtime::egui::access::Declared;
use craft_ui::runtime::windows::WindowHost;
use egui::{Pos2, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Map, Value, json};
use texturecraft_engine::Session;
use texturecraft_engine::geom::glam::Vec3;
use texturecraft_engine::geom::{Mesh, primitives};
use texturecraft_ui_egui::TextureCraftApp;

type H = Harness<'static, TextureCraftApp>;

const W: f32 = 1440.0;
const HT: f32 = 900.0;

fn window(session: Session, size: egui::Vec2) -> H {
    let mut h: H = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 30.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(move |cc| {
            let mut app = TextureCraftApp::new(cc, session);
            app.ui.prefs.language = "en".into();
            app
        });
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    WindowHost::of(&h.ctx).keep_access_tree();
    h.run_steps(20);
    h
}

fn plain_project() -> Session {
    Session::new_project("Material Ball", primitives::material_ball(), "builtin:material_ball", None, 512).expect("project")
}

/// A little figure in six parts, one texture set each.
fn figure_project() -> Session {
    let mut mesh = Mesh::default();
    let parts: [(&str, Vec3, Vec3); 6] = [
        ("Head", Vec3::new(0.0, 2.05, 0.0), Vec3::ZERO),
        ("Body", Vec3::new(0.0, 1.25, 0.0), Vec3::new(0.45, 0.5, 0.28)),
        ("Arm L", Vec3::new(-0.68, 1.3, 0.0), Vec3::new(0.14, 0.45, 0.14)),
        ("Arm R", Vec3::new(0.68, 1.3, 0.0), Vec3::new(0.14, 0.45, 0.14)),
        ("Leg L", Vec3::new(-0.22, 0.38, 0.0), Vec3::new(0.16, 0.38, 0.16)),
        ("Leg R", Vec3::new(0.22, 0.38, 0.0), Vec3::new(0.16, 0.38, 0.16)),
    ];
    for (name, at, half) in parts {
        let mut part = if half == Vec3::ZERO { primitives::sphere(0.32, 64, 32) } else { primitives::rounded_box(half, 0.06) };
        for p in &mut part.positions {
            *p += at;
        }
        part.materials = vec![name.to_owned()];
        for sub in &mut part.submeshes {
            sub.name = name.to_owned();
        }
        mesh.append(&part);
    }
    Session::new_project("Figure", mesh, "builtin:figure", None, 512).expect("project")
}

fn r4(rect: Rect) -> Value {
    let f = |v: f32| (v * 10.0).round() / 10.0;
    json!([f(rect.min.x), f(rect.min.y), f(rect.max.x), f(rect.max.y)])
}

struct Scene {
    id: &'static str,
    out: PathBuf,
    h: H,
    shots: Vec<Value>,
    log: Vec<Value>,
    info: Map<String, Value>,
    size: egui::Vec2,
}

impl Scene {
    fn new(id: &'static str, out: &Path, session: Session) -> Self {
        // The fill's Material tab needs room below the layers: the scenes that show it get a taller window
        let size = match id {
            "preset" => egui::vec2(W, 1160.0),
            "fills" | "fail" => egui::vec2(W, 1080.0),
            _ => egui::vec2(W, HT),
        };
        Self { id, out: out.to_path_buf(), h: window(session, size), shots: Vec::new(), log: Vec::new(), info: Map::new(), size }
    }

    /// Clicks the accessibility node with this role and label (as the UI tests do), and says whether it was there.
    fn press_node(&mut self, role: egui::Role, label: &str) -> bool {
        self.settle(4);
        let found = self.h.query_by_role_and_label(role, label).map(|node| node.click()).is_some();
        if !found {
            println!("[{}] NO NODE {role:?} {label:?}", self.id);
        }
        self.settle(6);
        // The pointer leaves, so the pictures show no cursor or hover
        self.h.remove_cursor();
        self.settle(4);
        found
    }

    /// Scrolls the node with this role and label into view.
    fn reach_node(&mut self, role: egui::Role, label: &str) -> bool {
        let found = self.h.query_by_role_and_label(role, label).map(|node| node.scroll_to_me()).is_some();
        self.settle(25);
        found
    }

    /// A fill layer's sources and the channels it writes, to compare two ways of setting them.
    fn fill_state(&self, id: u64) -> String {
        let project = &self.h.state().session.doc.project;
        project
            .layers
            .iter()
            .find(|(key, _)| key.0 == id)
            .map(|(_, layer)| {
                let sources = match &layer.kind {
                    texturecraft_engine::core::LayerKind::Fill(fill) => serde_json::to_string(&fill.sources).unwrap_or_default(),
                    _ => String::new(),
                };
                let channels: Vec<String> = layer.channels.keys().map(|channel| channel.id().to_owned()).collect();
                format!("{sources} | {}", channels.join(","))
            })
            .unwrap_or_default()
    }

    /// Runs a command the way the window does, and notes it.
    fn run(&mut self, command: &str, params: Value) -> Value {
        let reply = self.h.state_mut().run(command, params.clone());
        self.h.run_steps(2);
        match reply {
            Some(value) => {
                self.log.push(json!({"command": command, "params": params, "ok": true}));
                value
            }
            None => {
                println!("[{}] ERROR {command} {params}", self.id);
                self.log.push(json!({"command": command, "params": params, "ok": false}));
                Value::Null
            }
        }
    }

    fn layer(&mut self, command: &str, params: Value) -> u64 {
        self.run(command, params)["layer"].as_u64().unwrap_or(0)
    }

    fn note(&mut self, key: &str, value: Value) {
        self.info.insert(key.to_owned(), value);
    }

    fn settle(&mut self, steps: usize) {
        self.h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        for _ in 0..steps {
            self.h.step();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }

    /// Pictures the window and notes where everything is.
    fn shot(&mut self, name: &str) {
        self.shot_after(name, 40);
    }

    /// [`Scene::shot`] after `steps` frames: texture sets that are not shown compose a while later.
    fn shot_after(&mut self, name: &str, steps: usize) {
        self.settle(steps);
        let picture = match self.h.render() {
            Ok(picture) => picture,
            Err(error) => {
                println!("[{}] RENDER FAILED {name}: {error}", self.id);
                return;
            }
        };
        let file = format!("{}-{name}.jpg", self.id);
        let rgb = image::DynamicImage::ImageRgba8(picture).to_rgb8();
        let saved = std::fs::File::create(self.out.join(&file)).map_err(|e| e.to_string()).and_then(|f| {
            let mut writer = std::io::BufWriter::new(f);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 92).encode_image(&rgb).map_err(|e| e.to_string())
        });
        if let Err(error) = saved {
            println!("[{}] SAVE FAILED {name}: {error}", self.id);
        }
        let ctx = self.h.ctx.clone();
        let app = self.h.state();
        let selected: Vec<u64> = app.session.selected_layers().iter().map(|id| id.0).collect();
        let record = json!({
            "name": name,
            "file": file,
            "ts": app.session.ts(),
            "viewport": r4(app.viewport_rect),
            "selected": selected,
            "rows": rows(app, &ctx),
            "sets": sets(app, &ctx),
            "controls": controls(&ctx, self.size),
        });
        println!("[{}] SHOT {name}: {} rows", self.id, record["rows"].as_array().map_or(0, Vec::len));
        self.shots.push(record);
    }

    /// Right-clicks a place, as a person opens a context menu.
    fn context(&mut self, at: Pos2) {
        self.h.event(egui::Event::PointerMoved(at));
        self.h.step();
        self.h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
        self.h.step();
        self.h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
        self.h.step();
        self.h.remove_cursor();
        self.h.step();
    }

    fn escape(&mut self) {
        self.h.key_press(egui::Key::Escape);
        self.settle(4);
    }

    /// Clicks a place with the primary button, as a person does.
    fn press(&mut self, at: Pos2) {
        self.h.event(egui::Event::PointerMoved(at));
        self.h.step();
        self.h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        self.h.step();
        self.h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        self.h.step();
        self.h.remove_cursor();
        self.settle(6);
    }

    /// Turns the mouse wheel over a place, as a person scrolls a list: `dy` points down the list.
    fn wheel(&mut self, at: Pos2, dy: f32) {
        self.h.event(egui::Event::PointerMoved(at));
        self.h.step();
        self.h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -dy),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        self.settle(40);
        self.h.remove_cursor();
        self.settle(6);
    }

    /// The clickable control whose name starts with `name`, below `below`.
    fn find(&self, name: &str, below: f32) -> Option<Rect> {
        let host = WindowHost::of(&self.h.ctx);
        let tree = host.access_tree_view(egui::ViewportId::ROOT)?;
        tree.keys()
            .into_iter()
            .filter(|key| tree.declares_key(*key, Declared::Click))
            .filter_map(|key| Some((tree.name_of(key)?.trim().to_owned(), tree.bounds_of(key)?)))
            .find(|(found, rect)| found.starts_with(name) && rect.is_finite() && rect.is_positive() && rect.min.y >= below)
            .map(|(_, rect)| rect)
    }

    /// Clicks the control whose name starts with `name`, as a person would.
    fn click(&mut self, name: &str, below: f32) -> bool {
        self.settle(4);
        let Some(rect) = self.find(name, below) else {
            println!("[{}] NO CONTROL {name:?}", self.id);
            return false;
        };
        let at = rect.center();
        self.h.event(egui::Event::PointerMoved(at));
        self.h.step();
        self.h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        self.h.step();
        self.h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        self.h.step();
        self.h.remove_cursor();
        self.settle(4);
        true
    }

    /// Drags with the primary button from one place to another, in small steps.
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.h.event(egui::Event::PointerMoved(from));
        self.h.step();
        self.h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        self.h.step();
        for k in 1..=12 {
            self.h.event(egui::Event::PointerMoved(from.lerp(to, k as f32 / 12.0)));
            self.h.step();
        }
        self.h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        self.h.step();
        self.h.remove_cursor();
        self.settle(4);
    }

    /// The Layers panel alone in its column: no Texture Sets above it, no Properties below.
    fn tall_layers(&mut self) {
        self.click("Close Properties", 0.0);
        self.click("Close Texture Sets", 0.0);
    }

    /// Moves the split between two right-hand panels, found by its handle's top.
    fn split(&mut self, near_y: f32, to_y: f32) {
        let host = WindowHost::of(&self.h.ctx);
        let handle = host.access_tree_view(egui::ViewportId::ROOT).and_then(|tree| {
            tree.keys()
                .into_iter()
                .filter_map(|key| Some((tree.name_of(key)?.trim().to_owned(), tree.bounds_of(key)?)))
                .filter(|(name, rect)| name == "Resize panels" && rect.width() > rect.height() && rect.min.x > W * 0.6)
                .min_by(|a, b| (a.1.center().y - near_y).abs().total_cmp(&(b.1.center().y - near_y).abs()))
                .map(|(_, rect)| rect)
        });
        match handle {
            Some(rect) => self.drag(rect.center(), egui::pos2(rect.center().x, to_y)),
            None => println!("[{}] NO SPLIT near {near_y}", self.id),
        }
    }

    /// Where the Layers panel drew a part of a layer's row.
    fn row_part(&self, id: u64, part: u8) -> Option<Rect> {
        let ctx = &self.h.ctx;
        let pass = ctx.cumulative_pass_nr();
        let found = ctx.data(|data| data.get_temp::<(Rect, u64)>(egui::Id::unique(("agent pointer row", id, part))));
        found.filter(|(_, at)| pass.saturating_sub(*at) <= 2).map(|(rect, _)| rect)
    }

    /// The layers of the active texture set, top first, folders opened.
    fn stack(&self) -> Vec<u64> {
        let session = &self.h.state().session;
        let Some(set) = session.doc.project.texture_sets.get(session.ts()) else { return Vec::new() };
        set.stack.iter().rev().map(|id| id.0).collect()
    }

    fn finish(self) -> Value {
        let files: Vec<Value> = self.shots.iter().map(|s| s["file"].clone()).collect();
        let record = json!({"scene": self.id, "app": "texturecraft", "size": [self.size.x, self.size.y], "info": self.info, "log": self.log, "shots": self.shots});
        let _ = std::fs::write(self.out.join(format!("{}.json", self.id)), serde_json::to_string_pretty(&record).unwrap_or_default());
        json!({"scene": self.id, "shots": files})
    }
}

const PARTS: [(&str, u8); 7] = [("row", 0), ("eye", 1), ("name", 2), ("mode", 3), ("opacity", 4), ("mask", 5), ("thumb", 6)];

/// Every layer row the Layers panel drew on this pass or the one before, with its parts.
fn rows(app: &TextureCraftApp, ctx: &egui::Context) -> Vec<Value> {
    let pass = ctx.cumulative_pass_nr();
    let mut out = Vec::new();
    for (id, layer) in &app.session.doc.project.layers {
        let mut parts = Map::new();
        for (name, part) in PARTS {
            let found = ctx.data(|data| data.get_temp::<(Rect, u64)>(egui::Id::unique(("agent pointer row", id.0, part))));
            if let Some((rect, at)) = found
                && pass.saturating_sub(at) <= 2
            {
                parts.insert(name.to_owned(), r4(rect));
            }
        }
        if !parts.is_empty() {
            out.push(json!({"id": id.0, "name": layer.name, "visible": layer.visible, "parts": parts}));
        }
    }
    out
}

/// The texture sets' rows in the Texture Sets list.
fn sets(app: &TextureCraftApp, ctx: &egui::Context) -> Vec<Value> {
    let pass = ctx.cumulative_pass_nr();
    (0..app.session.set_count())
        .filter_map(|index| {
            let key = format!("texture_set_{index}");
            let found = ctx.data(|data| data.get_temp::<(Rect, u64)>(egui::Id::unique(("agent pointer spot", key.as_str()))));
            let (rect, at) = found?;
            (pass.saturating_sub(at) <= 2).then(|| json!({"ts": index, "r": r4(rect)}))
        })
        .collect()
}

/// Every named thing the window drew, as the access tree has it: its name, bounds and whether it is clicked.
fn controls(ctx: &egui::Context, size: egui::Vec2) -> Vec<Value> {
    let host = WindowHost::of(ctx);
    let Some(tree) = host.access_tree_view(egui::ViewportId::ROOT) else { return Vec::new() };
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    tree.keys()
        .into_iter()
        .filter_map(|key| {
            let name = tree.name_of(key)?.trim().to_owned();
            let rect = tree.bounds_of(key)?;
            if name.is_empty() || !rect.is_finite() || !rect.is_positive() || !screen.intersects(rect) {
                return None;
            }
            let click = tree.declares_key(key, Declared::Click);
            Some(json!({"n": name, "r": r4(rect), "c": click}))
        })
        .collect()
}

const TINTS: [&str; 10] = ["#B5542E", "#C9A23A", "#7A9A4A", "#3C6FA8", "#A04A6A", "#6B5A9A", "#9A4A22", "#5A8A8A", "#C97A3A", "#4A6A3A"];

/// A smart material: one drop, a folder of layers.
fn smart(sc: &mut Scene) {
    let materials = sc.run("material.list", json!({}));
    sc.note("materials", materials);
    sc.click("Close Properties", 0.0);
    let before = sc.stack();
    sc.shot("before");
    if sc.click("Add smart material", 0.0) {
        sc.shot("menu");
        sc.escape();
    }
    let folder = sc.layer("material.apply", json!({"material": "iron_rusted", "top": true}));
    sc.note("folder", json!(folder));
    sc.note("before_stack", json!(before));
    let after = sc.stack();
    sc.note("after_stack", json!(after));
    sc.shot("after");
}

/// One fill layer takes a whole material: channel by channel, or the Material side's one pick.
fn preset(sc: &mut Scene) {
    let fill = sc.layer("layer.add.fill", json!({"name": "Base coat", "color": "#7B7E86"}));
    sc.run("layer.select", json!({"layer": fill}));
    sc.note("layer", json!(fill));
    sc.shot("before_fill");
    sc.click("Material", 440.0);
    sc.shot("before");

    // What the one pick writes, to check the channel-by-channel way ends the same
    sc.run("layer.fill.material", json!({"layer": fill, "material": "copper"}));
    let whole = sc.fill_state(fill);
    sc.run("edit.undo", json!({}));

    // Every click: Copper's own sources, one channel at a time (the table values materials.rs builds copper from)
    let base = [0.955f32, 0.638, 0.538];
    let rough = 0.26f32;
    let steps = [
        json!({"layer": fill, "channel": "baseColor", "procedural": "clouds", "scale": 3.0, "seed": 5, "contrast": 1.0, "low": base.map(|v| v * 0.94), "high": base}),
        json!({"layer": fill, "channel": "metallic", "value": 1.0}),
        json!({"layer": fill, "channel": "roughness", "procedural": "clouds", "scale": 6.0, "seed": 7, "contrast": 1.0, "low": rough * 0.85, "high": (rough * 1.2).min(1.0)}),
        json!({"layer": fill, "channel": "normal", "enabled": false}),
        json!({"layer": fill, "channel": "height", "enabled": false}),
    ];
    for (k, step) in steps.iter().enumerate() {
        sc.run("layer.fill.set", step.clone());
        sc.shot(&format!("c{}", k + 1));
    }
    let by_channel = sc.fill_state(fill);
    println!("[preset] SAME AS THE PICK: {}", whole == by_channel);
    println!("[preset] pick: {whole}");
    println!("[preset] by channel: {by_channel}");
    sc.note("sameAsPick", json!(whole == by_channel));
    for _ in 0..steps.len() {
        sc.run("edit.undo", json!({}));
    }

    // The one pick, clicked as a person does: Material side, the material list, Copper
    let picked = sc.press_node(egui::Role::RadioButton, "Material");
    sc.shot("whole");
    if picked && sc.press_node(egui::Role::ComboBox, "None") {
        sc.reach_node(egui::Role::ListBoxOption, "Copper");
        sc.shot("list");
        if !sc.press_node(egui::Role::ListBoxOption, "Copper") {
            sc.escape();
        }
    }
    if !sc.fill_state(fill).contains("clouds") && !sc.fill_state(fill).contains("Clouds") {
        sc.run("layer.fill.material", json!({"layer": fill, "material": "copper"}));
    }
    sc.shot("after");
}

/// Tinted fill layers, see-through so each one shows on the ball.
fn tints(sc: &mut Scene, count: usize, name: &str) -> Vec<u64> {
    let mut ids = Vec::new();
    for k in 0..count {
        let id = sc.layer("layer.add.fill", json!({"name": format!("{name} {}", k + 1), "color": TINTS[k % TINTS.len()]}));
        sc.run("layer.blend", json!({"layer": id, "opacity": 0.3}));
        ids.push(id);
    }
    ids
}

/// Hide 6 neighbouring layers of 10.
fn hide(sc: &mut Scene) {
    sc.tall_layers();
    let ids = tints(sc, 10, "Tint");
    let stack = sc.stack();
    // Rows 3 to 8 from the top
    let targets: Vec<u64> = stack.iter().copied().filter(|id| ids.contains(id)).skip(2).take(6).collect();
    sc.note("targets", json!(targets));
    sc.shot("before");
    // One eye at a time, so a sweep can show each row's eye shut on the ball as it passes
    for (k, id) in targets.iter().enumerate() {
        sc.run("layer.visible", json!({"layers": [id], "visible": false}));
        // The ball and the 2D view compose in the background: wait long enough for each step to land whole
        sc.shot_after(&format!("step{}", k + 1), 240);
    }
    for _ in 0..targets.len() {
        sc.run("edit.undo", json!({}));
    }
    sc.run("layer.visible", json!({"layers": targets, "visible": false}));
    sc.shot("after");
    sc.run("edit.undo", json!({}));
    sc.run("layer.select", json!({"layer": targets[0]}));
    sc.run("layer.select", json!({"layer": targets[targets.len() - 1], "range": true}));
    sc.shot("sel");
    sc.run("layer.visible", json!({"visible": false}));
    sc.shot("after_sel");
}

/// Rename 12 layers: one command each.
fn rename(sc: &mut Scene) {
    sc.tall_layers();
    let mut ids = Vec::new();
    for k in 0..12 {
        let id = if k % 2 == 0 {
            let id = sc.layer("layer.add.fill", json!({"name": format!("Layer {}", k + 2), "color": TINTS[k % TINTS.len()]}));
            sc.run("layer.blend", json!({"layer": id, "opacity": 0.25}));
            id
        } else {
            sc.layer("layer.add.paint", json!({"name": format!("Layer {}", k + 2)}))
        };
        ids.push(id);
    }
    let names = ["Base metal", "Primer", "Paint", "Chips", "Edge wear", "Rust", "Grime", "Dust", "Leaks", "Scratches", "Decal", "Highlights"];
    let top_first: Vec<u64> = sc.stack().into_iter().filter(|id| ids.contains(id)).collect();
    sc.note("targets", json!(top_first));
    sc.note("names", json!(names));
    sc.shot("before");
    for (id, name) in top_first.iter().zip(names) {
        sc.run("layer.rename", json!({"layer": id, "name": name}));
    }
    sc.shot("after");
}

/// Delete 8 empty layers of 14: the layers with content stay.
fn delete_empty(sc: &mut Scene) {
    sc.tall_layers();
    let empty_at = [1, 3, 4, 7, 9];
    let mut empties = sc.stack();
    let mut kept = 0;
    for k in (0..12).rev() {
        if empty_at.contains(&k) {
            empties.push(sc.layer("layer.add.paint", json!({"name": format!("Paint {}", k + 1)})));
        } else {
            let id = sc.layer("layer.add.fill", json!({"name": format!("Fill {}", kept + 1), "color": TINTS[kept % TINTS.len()]}));
            sc.run("layer.blend", json!({"layer": id, "opacity": 0.3}));
            kept += 1;
        }
    }
    let top_first: Vec<u64> = sc.stack().into_iter().filter(|id| empties.contains(id)).collect();
    sc.note("targets", json!(top_first));
    sc.run("layer.select", json!({"layer": sc.stack()[0]}));
    sc.shot("before");
    for (k, id) in top_first.iter().enumerate() {
        let params = if k == 0 { json!({"layer": id}) } else { json!({"layer": id, "toggle": true}) };
        sc.run("layer.select", params);
    }
    sc.shot("sel");
    sc.run("layer.remove", json!({}));
    sc.shot("after");
    // One at a time, for the run of separate commands
    sc.run("edit.undo", json!({}));
    sc.run("layer.select", json!({"layer": sc.stack()[0]}));
    for (k, id) in top_first.iter().enumerate() {
        sc.run("layer.remove", json!({"layer": id}));
        sc.shot(&format!("b{k}"));
    }
}

/// Recolour 5 fill layers scattered through 10: one command each.
fn fills(sc: &mut Scene) {
    sc.click("Close Texture Sets", 0.0);
    sc.split(430.0, 600.0);
    let mut fills = Vec::new();
    for k in 0..8 {
        if [0, 2, 4, 5, 7].contains(&k) {
            let id = sc.layer("layer.add.fill", json!({"name": format!("Fill {}", fills.len() + 1), "color": TINTS[k]}));
            sc.run("layer.blend", json!({"layer": id, "opacity": 0.45}));
            fills.push(id);
        } else {
            sc.layer("layer.add.paint", json!({"name": format!("Paint {}", k + 1)}));
        }
    }
    let top_first: Vec<u64> = sc.stack().into_iter().filter(|id| fills.contains(id)).collect();
    sc.note("targets", json!(top_first));
    sc.note("color", json!("#3D7EA6"));
    sc.run("layer.select", json!({"layer": sc.stack()[0]}));
    sc.shot("before");
    // Each fill opens on its Fill tab; its colour is set on its Material tab
    for (k, id) in top_first.iter().enumerate() {
        sc.run("layer.select", json!({"layer": id}));
        sc.shot(&if k == 0 { "pick0".to_owned() } else { format!("f{k}") });
        if !sc.press_node(egui::Role::Tab, "Material") {
            sc.click("Material", 560.0);
        }
        sc.shot(&format!("p{k}"));
        sc.run("layer.fill.set", json!({"layer": id, "channel": "baseColor", "color": "#3D7EA6"}));
        sc.shot(&format!("s{k}"));
    }
    sc.shot("after");
}

/// Instance one layer into the other 5 texture sets.
fn instance(sc: &mut Scene) {
    sc.run("viewport.frame", json!({}));
    sc.click("Close Properties", 0.0);
    sc.split(203.0, 330.0);
    let source = sc.layer("layer.add.fill", json!({"name": "Clay paint", "color": "#A5603A", "roughness": 0.45}));
    sc.run("layer.select", json!({"layer": source}));
    sc.note("source", json!(source));
    sc.shot("before");
    match sc.row_part(source, 0) {
        Some(row) => {
            sc.context(row.center());
            sc.shot("menu");
            sc.escape();
        }
        None => println!("[inst] NO ROW for the menu"),
    }
    // The viewport composes a texture set once it has been shown, so each set is shown once before the picture
    sc.run("layer.instantiateAll", json!({"layer": source}));
    for ts in 1..6 {
        sc.run("textureSet.select", json!({"ts": ts}));
        sc.settle(40);
    }
    sc.run("textureSet.select", json!({"ts": 0}));
    sc.shot_after("after", 60);
    sc.run("edit.undo", json!({}));

    // One set at a time, as a person does it: Copy layer on Head's row, then in each set Paste layer as instance
    if let Some(row) = sc.row_part(source, 0) {
        sc.context(row.center());
        if !sc.click("Copy layer", 0.0) {
            sc.escape();
        }
    }
    let mut paste = Map::new();
    for ts in 1..6 {
        sc.run("textureSet.select", json!({"ts": ts}));
        sc.shot_after(&format!("v{ts}"), 60);
        let top = sc.stack().first().copied();
        let at = top.and_then(|id| sc.row_part(id, 0)).map(|row| row.center());
        let count = sc.stack().len();
        let mut pasted = false;
        if let Some(at) = at {
            sc.context(at);
            sc.shot(&format!("m{ts}"));
            pasted = sc.click("Paste layer as instance", 0.0) && sc.stack().len() > count;
            if !pasted {
                sc.escape();
            }
            paste.insert(ts.to_string(), json!({"row": top, "at": [at.x, at.y], "clicked": pasted}));
        }
        if !pasted {
            sc.run("layer.instance", json!({"layer": source, "ts": ts}));
        }
        sc.shot_after(&format!("r{ts}"), 60);
    }
    sc.note("paste", Value::Object(paste));
    sc.run("textureSet.select", json!({"ts": 0}));
    sc.shot_after("after_runs", 60);
}

const NAMES_40: [&str; 40] = [
    "Base metal", "Primer", "Paint", "Chips", "Edge wear", "Rust", "Grime", "Dust", "Leaks", "Scratches",
    "Decal", "Highlights", "Cavity dirt", "Soot", "Oil", "Water stains", "Fingerprints", "Bolts", "Seams", "Rivets",
    "Panel lines", "Dents", "Weld marks", "Peeling", "Fade", "Sun bleach", "Mud", "Moss", "Bird marks", "Cracks",
    "Burns", "Polish", "Wax", "Labels", "Numbers", "Hazard stripes", "Tape", "Paint drips", "Overspray", "Clear coat",
];

/// Rename 40 layers: more than the Layers panel shows, so the list scrolls (with the wheel) to reach them.
fn many(sc: &mut Scene) {
    sc.tall_layers();
    let mut ids = Vec::new();
    for k in 0..40 {
        let id = if k % 4 == 0 {
            let id = sc.layer("layer.add.fill", json!({"name": format!("Layer {}", k + 2), "color": TINTS[(k / 4) % TINTS.len()]}));
            sc.run("layer.blend", json!({"layer": id, "opacity": 0.2}));
            id
        } else {
            sc.layer("layer.add.paint", json!({"name": format!("Layer {}", k + 2)}))
        };
        ids.push(id);
    }
    let top_first: Vec<u64> = sc.stack().into_iter().filter(|id| ids.contains(id)).collect();
    sc.note("targets", json!(top_first));
    sc.note("names", json!(NAMES_40.to_vec()));
    // The list opens at its top
    sc.settle(10);
    let first = sc.row_part(top_first[0], 0);
    let at = first.map_or(egui::pos2(W - 200.0, 400.0), |r| r.center());
    sc.note("wheelAt", json!([at.x, at.y]));
    sc.wheel(at, -100_000.0);
    sc.shot("b0");
    const STEP: f32 = 300.0;
    sc.note("step", json!(STEP));
    let mut rolls = 0;
    for k in 1..=8 {
        if sc.row_part(*top_first.last().unwrap_or(&0), 0).is_some() {
            break;
        }
        sc.wheel(at, STEP);
        rolls = k;
        sc.shot(&format!("b{k}"));
    }
    sc.note("rolls", json!(rolls));
    for (id, name) in top_first.iter().zip(NAMES_40) {
        sc.run("layer.rename", json!({"layer": id, "name": name}));
    }
    sc.wheel(at, -100_000.0);
    sc.shot("a0");
    for k in 1..=rolls {
        sc.wheel(at, STEP);
        sc.shot(&format!("a{k}"));
    }
}

/// Hide 4 layers when 2 of them sit in a closed folder: the folder is opened to reach them.
fn folder(sc: &mut Scene) {
    sc.tall_layers();
    // Bottom up: each new layer lands on top
    let order = ["Tint 1", "Shadow", "Tint 2", "Rust", "Scratches", "Edge wear", "Dust", "Tint 3", "Gloss", "Tint 4"];
    let mut by_name = Map::new();
    for (k, name) in order.iter().enumerate() {
        let id = sc.layer("layer.add.fill", json!({"name": name, "color": TINTS[k % TINTS.len()]}));
        sc.run("layer.blend", json!({"layer": id, "opacity": 0.3}));
        by_name.insert((*name).to_owned(), json!(id));
    }
    let id = |name: &str| by_name.get(name).and_then(Value::as_u64).unwrap_or(0);
    let inside = [id("Dust"), id("Edge wear"), id("Scratches"), id("Rust")];
    let folder = sc.layer("layer.group", json!({"layers": inside}));
    sc.run("layer.rename", json!({"layer": folder, "name": "Wear"}));
    let targets = [id("Gloss"), id("Dust"), id("Scratches"), id("Shadow")];
    sc.note("folder", json!(folder));
    sc.note("inside", json!(inside));
    sc.note("targets", json!(targets));
    sc.run("layer.select", json!({"layer": id("Tint 4")}));
    sc.settle(10);
    // The folder's caret sits after the eye column (dock.rs: row padding 7, eye column 20, caret centre 6)
    let caret = sc.row_part(folder, 0).map(|r| egui::pos2(r.left() + 33.0, r.center().y));
    sc.note("caret", json!(caret.map(|c| [c.x, c.y])));
    let rows_open = sc.stack().len();
    if let Some(at) = caret {
        sc.press(at);
    }
    let closed = sc.row_part(inside[0], 0).is_none();
    println!("[folder] closed by the caret: {closed} ({rows_open} top rows)");
    sc.note("closedByCaret", json!(closed));
    sc.shot("before");
    if let Some(at) = caret {
        sc.press(at);
    }
    sc.note("openedByCaret", json!(sc.row_part(inside[0], 0).is_some()));
    sc.shot("open");
    for (k, layer) in targets.iter().enumerate() {
        let params = if k == 0 { json!({"layer": layer}) } else { json!({"layer": layer, "toggle": true}) };
        sc.run("layer.select", params);
    }
    sc.shot("sel");
    sc.run("layer.visible", json!({"visible": false}));
    sc.shot("after_sel");
    sc.run("edit.undo", json!({}));
    sc.run("layer.select", json!({"layer": id("Tint 4")}));
    sc.run("layer.visible", json!({"layers": targets, "visible": false}));
    sc.shot("after");
}

/// Recolour 5 layers when one of them is a paint layer: its command fails and the run goes on.
fn fail(sc: &mut Scene) {
    sc.click("Close Texture Sets", 0.0);
    sc.split(430.0, 600.0);
    let mut fills = Vec::new();
    let mut paint = 0;
    for k in 0..8 {
        if [0, 2, 5, 7].contains(&k) {
            let id = sc.layer("layer.add.fill", json!({"name": format!("Fill {}", fills.len() + 1), "color": TINTS[k]}));
            sc.run("layer.blend", json!({"layer": id, "opacity": 0.45}));
            fills.push(id);
        } else {
            let id = sc.layer("layer.add.paint", json!({"name": format!("Paint {}", k + 1)}));
            if k == 4 {
                paint = id;
            }
        }
    }
    let top_first: Vec<u64> = sc.stack().into_iter().filter(|id| fills.contains(id) || *id == paint).collect();
    let fail_at = top_first.iter().position(|id| *id == paint).unwrap_or(0);
    sc.note("targets", json!(top_first));
    sc.note("failAt", json!(fail_at));
    sc.note("color", json!("#3D7EA6"));
    sc.run("layer.select", json!({"layer": sc.stack()[0]}));
    sc.shot("before");
    for (k, id) in top_first.iter().enumerate() {
        sc.run("layer.select", json!({"layer": id}));
        sc.shot(&if k == 0 { "pick0".to_owned() } else { format!("f{k}") });
        if *id == paint {
            // A paint layer has no fill to set: the command is refused
            sc.run("layer.fill.set", json!({"layer": id, "channel": "baseColor", "color": "#3D7EA6"}));
            sc.shot(&format!("x{k}"));
            continue;
        }
        if !sc.press_node(egui::Role::Tab, "Material") {
            sc.click("Material", 560.0);
        }
        sc.shot(&format!("p{k}"));
        sc.run("layer.fill.set", json!({"layer": id, "channel": "baseColor", "color": "#3D7EA6"}));
        sc.shot(&format!("s{k}"));
    }
    sc.shot("after");
}

/// Undo 12 renames: Ctrl+Z twelve times, or one click on the History panel's step before them.
fn undo(sc: &mut Scene) {
    sc.tall_layers();
    let mut ids = Vec::new();
    for k in 0..12 {
        let id = if k % 2 == 0 {
            let id = sc.layer("layer.add.fill", json!({"name": format!("Layer {}", k + 2), "color": TINTS[k % TINTS.len()]}));
            sc.run("layer.blend", json!({"layer": id, "opacity": 0.25}));
            id
        } else {
            sc.layer("layer.add.paint", json!({"name": format!("Layer {}", k + 2)}))
        };
        ids.push(id);
    }
    let names = ["Base metal", "Primer", "Paint", "Chips", "Edge wear", "Rust", "Grime", "Dust", "Leaks", "Scratches", "Decal", "Highlights"];
    let top_first: Vec<u64> = sc.stack().into_iter().filter(|id| ids.contains(id)).collect();
    for (id, name) in top_first.iter().zip(names) {
        sc.run("layer.rename", json!({"layer": id, "name": name}));
    }
    sc.note("targets", json!(top_first));
    // The renames ran in stack order, top first, so the undo takes them back bottom first
    sc.note("names", json!(names));
    // History floats over the right-hand column when it first opens: it is moved over the 3D view, by its title bar
    let opened = sc.click("History", 0.0);
    sc.settle(10);
    if opened {
        sc.drag(egui::pos2(1060.0, 200.0), egui::pos2(520.0, 200.0));
    }
    sc.shot("before");
    for k in 1..=12 {
        sc.run("edit.undo", json!({}));
        sc.shot(&format!("u{k}"));
    }
    sc.shot("after");
}

/// A scene: its name, what it does and the project it starts from.
type Bulk = (&'static str, fn(&mut Scene), fn() -> Session);

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output folder"));
    // One scene by name, or several in BULK_ONLY (comma separated), so a rerun pictures only what changed
    let only: Option<Vec<String>> = std::env::args().nth(2).or_else(|| std::env::var("BULK_ONLY").ok()).map(|v| v.split(',').map(|s| s.trim().to_owned()).collect());
    std::fs::create_dir_all(&out).unwrap();
    let scenes: [Bulk; 11] = [
        ("smart", smart, || texturecraft_engine::sample_session(512, 64).expect("sample")),
        ("preset", preset, || texturecraft_engine::sample_session(512, 64).expect("sample")),
        ("hide", hide, plain_project),
        ("rename", rename, plain_project),
        ("delEmpty", delete_empty, plain_project),
        ("fills", fills, plain_project),
        ("inst", instance, figure_project),
        ("many", many, plain_project),
        ("folder", folder, plain_project),
        ("fail", fail, plain_project),
        ("undo", undo, plain_project),
    ];
    let mut index = Vec::new();
    for (id, build, project) in scenes {
        if only.as_ref().is_some_and(|only| !only.iter().any(|o| o == id)) {
            continue;
        }
        let start = std::time::Instant::now();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut sc = Scene::new(id, &out, project());
            build(&mut sc);
            sc.finish()
        }));
        match done {
            Ok(record) => index.push(record),
            Err(_) => {
                println!("SCENE {id} PANICKED");
                index.push(json!({"scene": id, "panicked": true}));
            }
        }
        println!("SCENE {id} took {:.1}s", start.elapsed().as_secs_f32());
    }
    let _ = std::fs::write(out.join("index.json"), serde_json::to_string_pretty(&json!(index)).unwrap_or_default());
}
