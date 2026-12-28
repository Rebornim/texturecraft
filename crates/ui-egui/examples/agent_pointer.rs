//! Trial: an agent session through TextureCraft's real agent link, recorded frame by frame. Each command is done
//! through the window: the pointer goes to the control and the window gets the click, drag or key there.
//!
//! `agent_pointer OUT tour [FROM TO]`: the tester's tour (pointer-report-texturecraft-bulk3), its steps in order.
//! `agent_pointer OUT shared`: the person and the agent sharing the window.
use craft_automation as automation;
#[path = "rig/mod.rs"]
mod rig;
use automation::agents::{AgentSettings, AgentSwitch};
use automation::pointer;
use egui_kittest::Harness;
use serde_json::{Value, json};
use texturecraft_engine::core::{EffectKind, GeneratorKind};
use texturecraft_ui_egui::{TextureCraftApp, agents::Agents};

/// Signs in as an agent's client does.
fn connect(addr: std::net::SocketAddr, token: &str) -> automation::client::ControlClient {
    automation::client::ControlClient::connect_challenged(addr, token).expect("signed in")
}

/// The sample's smart material's first generator of `kind` in texture set 0
fn generator_of(app: &TextureCraftApp, kind: GeneratorKind) -> u64 {
    let project = &app.session.doc.project;
    project
        .layers
        .values()
        .filter(|layer| project.locate(layer.id).is_some_and(|(ts, ..)| ts == 0))
        .flat_map(|layer| layer.content_effects.iter().chain(layer.mask.iter().flat_map(|mask| mask.effects.iter())))
        .find(|effect| matches!(&effect.kind, EffectKind::Generator(generator) if generator.kind == kind))
        .map_or(0, |effect| effect.id.0)
}

/// The tour's areas: the first step of each (1-based) and its name
const AREAS: [(usize, &str); 13] = [
    (1, "Material build"),
    (18, "Texture sets"),
    (28, "Layers"),
    (67, "Fill"),
    (80, "Masks"),
    (96, "Effects"),
    (129, "Smart material"),
    (132, "Tools"),
    (169, "Viewport"),
    (188, "Camera"),
    (211, "Swatches"),
    (213, "Undo"),
    (215, "Cleanup"),
];

fn area_of(step: usize) -> &'static str {
    AREAS.iter().rev().find(|(first, _)| step >= *first).map_or("-", |(_, name)| name)
}

/// The tester's tour, its 219 steps (pointer-report-texturecraft-bulk3-2026-12-17, the per-step table) with the
/// values an agent sends. `view` is the 3D view's size in its own pixels; `dirt` the sample material's Dirt generator.
fn tour_calls(view: [f32; 2], dirt: u64) -> Vec<(&'static str, Value)> {
    let at = |x: f32, y: f32| json!({"x": (x * view[0]).round(), "y": (y * view[1]).round(), "viewport": view});
    let points = |list: &[(f32, f32)]| {
        json!({"points": list.iter().map(|(x, y)| json!([(x * view[0]).round(), (y * view[1]).round()])).collect::<Vec<_>>(), "viewport": view})
    };
    let stroke = points(&[(0.42, 0.42), (0.46, 0.44), (0.5, 0.45), (0.54, 0.44), (0.58, 0.42)]);
    let with = |mut base: Value, key: &str, value: Value| {
        base[key] = value;
        base
    };
    vec![
        // Material build
        ("textureSet.select", json!({"ts": 0})),
        ("layer.add.group=wp", json!({"name": "Agent Worn Paint"})),
        ("layer.add.fill=steel", json!({"name": "Steel", "color": "#8C9096", "roughness": 0.35, "metallic": 1.0})),
        ("layer.add.fill=blue", json!({"name": "Blue paint", "color": "#2F5C9E", "roughness": 0.5})),
        ("layer.add.fill=grime", json!({"name": "Grime", "color": "#3A3127", "roughness": 0.9})),
        ("layer.move", json!({"layer": "$steel", "above": "$wp", "inside": true})),
        ("layer.move", json!({"layer": "$blue", "above": "$wp", "inside": true})),
        ("layer.move", json!({"layer": "$grime", "above": "$wp", "inside": true})),
        ("layer.move", json!({"layer": "$blue", "above": "$steel"})),
        ("layer.move", json!({"layer": "$grime", "above": "$blue"})),
        ("mask.add.white", json!({"layer": "$blue"})),
        ("effect.add.generator=wear", json!({"layer": "$blue", "generator": "edgeWear"})),
        ("effect.set", json!({"effect": "$wear", "wearLevel": 0.6, "wearContrast": 0.4})),
        ("mask.add.black", json!({"layer": "$grime"})),
        ("effect.add.generator=dirtgen", json!({"layer": "$grime", "generator": "dirt"})),
        ("layer.blend", json!({"layer": "$grime", "channel": "baseColor", "opacity": 0.8})),
        ("layer.instance=wpi", json!({"layer": "$wp", "ts": 1})),
        // Texture sets
        ("textureSet.select", json!({"ts": 1})),
        ("textureSet.select", json!({"ts": 0})),
        ("textureSet.visible", json!({"ts": 1, "visible": false})),
        ("textureSet.visible", json!({"ts": 1, "visible": true})),
        ("textureSet.visibility", json!({"mode": "solo"})),
        ("textureSet.visibility", json!({"mode": "showAll"})),
        ("textureSet.rename", json!({"ts": 0, "name": "Agent Ball"})),
        ("textureSet.rename", json!({"ts": 0, "reset": true})),
        ("textureSet.settings", json!({"ts": 0, "description": "Agent test set"})),
        ("textureSet.settings", json!({"ts": 0, "description": ""})),
        // Layers
        ("layer.add.group=test", json!({"name": "Agent test"})),
        ("layer.add.paint=paint", json!({"name": "Agent paint"})),
        ("layer.add.fill=fill", json!({"name": "Agent fill"})),
        ("layer.move", json!({"layer": "$paint", "above": "$test", "inside": true})),
        ("layer.move", json!({"layer": "$fill", "above": "$test", "inside": true})),
        ("layer.move", json!({"layer": "$fill", "delta": -1})),
        ("layer.move", json!({"layer": "$fill", "delta": 1})),
        ("layer.select", json!({"layer": "$fill"})),
        ("layer.select", json!({"layer": "$paint", "toggle": true})),
        ("layer.select", json!({"all": true})),
        ("layer.select", json!({"layer": "$fill", "target": "mask"})),
        ("layer.colorTag", json!({"layer": "$fill", "tag": 3})),
        ("layer.colorTag", json!({"layer": "$fill"})),
        ("layer.blend", json!({"layer": "$fill", "channel": "baseColor", "mode": "multiply"})),
        ("layer.blend", json!({"layer": "$fill", "channel": "baseColor", "mode": "normal"})),
        ("layer.blending.set", json!({"layer": "$fill", "channels": {"roughness": {"opacity": 0.5}}})),
        ("layer.blend", json!({"layer": "$fill", "channel": "roughness", "enabled": false})),
        ("layer.blend", json!({"layer": "$fill", "channel": "roughness", "enabled": true})),
        ("layer.visible", json!({"layer": "$fill", "visible": false})),
        ("layer.visible", json!({"layer": "$fill", "visible": true})),
        ("layer.rename", json!({"layer": "$fill", "name": "Agent fill renamed"})),
        ("layer.duplicate=dup", json!({"layer": "$fill"})),
        ("layer.remove", json!({"layer": "$dup"})),
        ("layer.copy", json!({"layer": "$fill"})),
        ("layer.paste=pasted", json!({})),
        ("layer.cut", json!({"layer": "$pasted"})),
        ("layer.paste=pasted2", json!({})),
        ("layer.remove", json!({"layer": "$pasted2"})),
        ("layer.copy", json!({"layer": "$fill"})),
        ("layer.pasteInstance=inst", json!({})),
        ("layer.remove", json!({"layer": "$inst"})),
        ("layer.instance=inst2", json!({"layer": "$fill", "ts": 1})),
        ("layer.group", json!({"layer": "$paint"})),
        ("layer.set", json!({"layer": "$fill", "heightMask": {"enabled": true}})),
        ("layer.set", json!({"layer": "$fill", "heightMask": {"enabled": false}})),
        ("layer.set", json!({"layer": "$fill", "geometryMask": ["Ball"]})),
        ("layer.set", json!({"layer": "$fill", "geometryMask": null})),
        ("layer.layersAt", at(0.5, 0.45)),
        ("layer.pickAt", at(0.5, 0.45)),
        // Fill
        ("layer.fill.set", json!({"layer": "$fill", "channel": "baseColor", "color": "#B03A2E"})),
        ("layer.fill.set", json!({"layer": "$fill", "channel": "roughness", "value": 0.3})),
        ("layer.fill.material", json!({"layer": "$fill", "material": "copper"})),
        ("layer.fill.projection", json!({"layer": "$fill", "projection": "triplanar"})),
        ("layer.fill.projection", json!({"layer": "$fill", "projection": "planar"})),
        ("layer.fill.resetFrame", json!({"layer": "$fill"})),
        ("layer.fill.projection", json!({"layer": "$fill", "projection": "uv"})),
        ("layer.fill.resetProjection", json!({"layer": "$fill"})),
        ("layer.fill.copyChannel", json!({"layer": "$fill", "from": "roughness", "to": "metallic"})),
        ("folder.contents.set", json!({"layer": "$test", "scale": 2.0})),
        ("folder.contents.set", json!({"layer": "$test", "rotation": 30.0})),
        ("folder.randomizeSeeds", json!({"layer": "$test"})),
        ("folder.contents.reset", json!({"layer": "$test"})),
        // Masks
        ("mask.add.white", json!({"layer": "$fill"})),
        ("mask.invert", json!({"layer": "$fill"})),
        ("mask.invertBackground", json!({"layer": "$fill"})),
        ("mask.toggle", json!({"layer": "$fill", "enabled": false})),
        ("mask.toggle", json!({"layer": "$fill", "enabled": true})),
        ("mask.clear", json!({"layer": "$fill"})),
        ("mask.copy", json!({"layer": "$fill"})),
        ("mask.paste", json!({"layer": "$paint"})),
        ("mask.remove", json!({"layer": "$paint"})),
        ("mask.add.colorSelection=cs", json!({"layer": "$paint"})),
        ("effect.colorSelection.pick", with(at(0.5, 0.45), "effect", json!("$cs"))),
        ("mask.remove", json!({"layer": "$paint"})),
        ("mask.add.heightCombination", json!({"layer": "$paint"})),
        ("mask.remove", json!({"layer": "$paint"})),
        ("mask.smart.apply", json!({"layer": "$paint", "name": "Edges Worn"})),
        ("mask.remove", json!({"layer": "$paint"})),
        // Effects
        ("effect.add.levels=lv", json!({"layer": "$fill", "target": "content"})),
        ("effect.add.filter=blur", json!({"layer": "$fill", "target": "content", "filter": "blur"})),
        ("effect.add.paint=pe", json!({"layer": "$fill", "target": "content"})),
        ("effect.add.generator=curv", json!({"layer": "$fill", "generator": "curvature"})),
        ("effect.add.compare=cmp", json!({"layer": "$fill"})),
        ("effect.add.anchor=anc", json!({"layer": "$fill"})),
        ("effect.add.generator=dist", json!({"layer": "$fill", "generator": "3dDistance"})),
        ("effect.generator.pickPoint", with(at(0.5, 0.45), "effect", json!("$dist"))),
        ("effect.set", json!({"effect": "$blur", "visible": false})),
        ("effect.set", json!({"effect": "$blur", "visible": true})),
        ("effect.set", json!({"effect": "$blur", "opacity": 0.5})),
        ("effect.set", json!({"effect": "$blur", "name": "Agent blur"})),
        ("effect.set", json!({"effect": "$blur", "filter": "sharpen"})),
        ("effect.filter.restoreDefaults", json!({"effect": "$blur"})),
        ("effect.moveUp", json!({"effect": "$lv"})),
        ("effect.moveDown", json!({"effect": "$lv"})),
        ("effect.move", json!({"effect": "$lv", "index": 0})),
        ("effect.duplicate=dupf", json!({"effect": "$blur"})),
        ("effect.remove", json!({"effect": "$dupf"})),
        ("effect.copy", json!({"effect": "$blur"})),
        ("effect.paste=pf", json!({"layer": "$paint", "target": "content"})),
        ("effect.cut", json!({"effect": "$pf"})),
        ("effect.blending.copy", json!({"effect": "$blur"})),
        ("effect.blending.paste", json!({"effect": "$lv"})),
        ("effect.blending.modeToEveryChannel", json!({"effect": "$blur"})),
        ("effect.blending.opacityToEveryChannel", json!({"effect": "$blur"})),
        ("effect.blending.bothToEveryChannel", json!({"effect": "$blur"})),
        ("effect.histogram", json!({"effect": "$lv"})),
        ("effect.remove", json!({"effect": "$cmp"})),
        ("effect.remove", json!({"effect": "$anc"})),
        ("effect.set", json!({"effect": dirt, "wearLevel": 0.7})),
        ("effect.set", json!({"effect": dirt, "visible": false})),
        ("effect.set", json!({"effect": dirt, "visible": true})),
        // Smart material
        ("material.apply=sm", json!({"material": "copper_patina"})),
        ("layer.remove", json!({"layer": "$sm"})),
        ("layer.instantiateAll", json!({"layer": "$fill", "copy": true})),
        // Tools
        ("layer.select", json!({"layer": "$paint"})),
        ("tool.paint", json!({})),
        ("brush.preset.apply", json!({"preset": "Basic hard"})),
        ("tool.brush", json!({"size": 12.0})),
        ("tool.brush", json!({"flow": 60.0, "hardness": 80.0})),
        ("tool.material", json!({"channel": "baseColor", "color": "#D02020"})),
        ("tool.material", json!({"channel": "roughness", "value": 0.2})),
        ("tool.material", json!({"channel": "baseColor", "solo": true})),
        ("tool.stroke", stroke.clone()),
        ("tool.strokeUv", json!({"points": [[0.2, 0.2], [0.3, 0.25], [0.4, 0.3]]})),
        ("tool.eraser", json!({})),
        ("tool.stroke", points(&[(0.44, 0.5), (0.5, 0.52), (0.56, 0.5)])),
        ("tool.projection", json!({})),
        ("tool.polygonFill", json!({})),
        ("tool.fillMode", json!({"mode": "triangle"})),
        ("tool.click", at(0.5, 0.4)),
        ("tool.fillMode", json!({"mode": "uvIsland"})),
        ("tool.fillSelection", json!({"hitTest": "containedCenter"})),
        (
            "tool.click",
            json!({"x0": (0.45 * view[0]).round(), "y0": (0.4 * view[1]).round(), "x1": (0.55 * view[0]).round(), "y1": (0.5 * view[1]).round(), "viewport": view}),
        ),
        ("tool.clone", json!({})),
        ("tool.cloneSource", at(0.48, 0.4)),
        ("tool.stroke", points(&[(0.52, 0.5), (0.55, 0.52), (0.58, 0.5)])),
        ("tool.clone.relative", json!({})),
        ("tool.clone.absolute", json!({})),
        ("tool.smudge", json!({})),
        ("tool.stroke", points(&[(0.45, 0.55), (0.5, 0.56)])),
        ("tool.swapMaskValue", json!({})),
        ("tool.swapMaskValue", json!({})),
        ("tool.geometryMask", json!({})),
        ("tool.click", at(0.5, 0.45)),
        ("tool.click", at(0.5, 0.45)),
        ("tool.path", points(&[(0.42, 0.4), (0.5, 0.36), (0.58, 0.4)])),
        ("tool.path", json!({"corners": [false, true, false]})),
        ("tool.colorPicker", json!({})),
        ("tool.click", at(0.5, 0.45)),
        ("tool.state", json!({})),
        ("tool.paint", json!({})),
        // Viewport
        ("viewport.view", json!({"mode": "uvChecker"})),
        ("viewport.view", json!({"mode": "normalHeightMesh"})),
        ("viewport.view", json!({"mode": "material"})),
        ("viewport.nextChannel", json!({})),
        ("viewport.previousChannel", json!({})),
        ("viewport.nextMeshMap", json!({})),
        ("viewport.previousMeshMap", json!({})),
        ("viewport.displayMaterial", json!({})),
        ("view.solo", json!({"layer": "$fill"})),
        ("view.solo", json!({"layer": null})),
        ("viewport.quickMask", json!({"enabled": true})),
        ("viewport.quickMask.edit", json!({"editing": true})),
        ("viewport.quickMask.invert", json!({})),
        ("viewport.quickMask.clear", json!({})),
        ("viewport.quickMask.edit", json!({"editing": false})),
        ("viewport.quickMask", json!({"enabled": false})),
        ("viewport.frameSelection", json!({})),
        ("viewport.frame", json!({"target": "all"})),
        ("viewport.focusAt", at(0.5, 0.45)),
        // Camera
        ("camera.view.back", json!({})),
        ("camera.view.left", json!({})),
        ("camera.view.right", json!({})),
        ("camera.view.top", json!({})),
        ("camera.view.bottom", json!({})),
        ("camera.view", json!({"view": "front"})),
        ("camera.orthographic", json!({})),
        ("camera.perspective", json!({})),
        ("camera.rotation.free", json!({})),
        ("camera.rotation.constrained", json!({})),
        ("camera.snapRotate.left", json!({})),
        ("camera.snapRotate.right", json!({})),
        ("camera.snapRotate.up", json!({})),
        ("camera.snapRotate.down", json!({})),
        ("camera.orbit", json!({"dx": 30.0, "dy": 10.0})),
        ("camera.add", json!({"name": "Agent cam"})),
        ("camera.rename", json!({"index": 0, "to": "Agent cam 2"})),
        ("camera.select", json!({})),
        ("camera.next", json!({})),
        ("camera.previous", json!({})),
        ("camera.bookmark1", json!({})),
        ("camera.remove", json!({"index": 0})),
        ("camera.select", json!({})),
        // Swatches
        ("swatch.add", json!({"color": "#33AA55"})),
        ("swatch.remove", json!({"index": 0})),
        // Undo
        ("edit.undo", json!({})),
        ("edit.redo", json!({})),
        // Cleanup
        ("textureSet.select", json!({"ts": 1})),
        ("layer.remove", json!({"layers": ["$inst2", "$wpi"]})),
        ("textureSet.select", json!({"ts": 0})),
        ("layer.remove", json!({"layer": "$test"})),
        ("layer.select", json!({"layer": "$wp"})),
    ]
}

/// The person and the agent sharing the window
fn shared_calls() -> Vec<(&'static str, Value)> {
    vec![
        // 0: the person clicks while the agent clicks: refused, the pointer shakes
        ("layer.add.paint=a", json!({"name": "Shared A"})),
        // 1: the person's mouse button is held as it comes: done at once, without the show
        ("layer.rename", json!({"layer": "$a", "name": "Shared A1"})),
        // 2: shown
        ("layer.rename", json!({"layer": "$a", "name": "Shared A2"})),
        // 3: shown; the person adds a layer of their own after it
        ("layer.visible", json!({"layer": "$a", "visible": false})),
        // 4: the agent's undo would take back the person's layer: refused
        ("edit.undo", json!({})),
        // 5: Esc while the agent clicks: taken back, stopped
        ("layer.add.fill=b", json!({"name": "Shared B"})),
        // 6: refused, stopped
        ("layer.visible", json!({"layer": "$a", "visible": true})),
        // 7: the person said so in the chat
        ("agent.resume", json!({})),
        // 8: shown again
        ("layer.add.fill=b", json!({"name": "Shared B"})),
        // 9: locked: the person's clicks between commands and during this one are refused
        ("layer.colorTag", json!({"layer": "$b", "tag": 2})),
        // 10: unlocked again
        ("layer.colorTag", json!({"layer": "$b", "tag": 4})),
        // 11: the agent takes back its own change
        ("edit.undo", json!({})),
        // 12-14: a layer undone; the next one gets a new id
        ("layer.add.paint=c", json!({"name": "Shared C"})),
        ("edit.undo", json!({})),
        ("layer.add.paint=d", json!({"name": "Shared D"})),
        // 15: Esc while the agent drags the row: nothing of the move stays
        ("layer.move", json!({"layer": "$d", "delta": -1})),
        ("agent.resume", json!({})),
        // 17: the project as it ends
        ("project.inspect", json!({})),
    ]
}

/// Where the person clicks: the menu bar's empty end, where a click does nothing
const CLEAR: egui::Pos2 = egui::pos2(1500.0, 11.0);

/// What the person does in the shared-window scene: after `replies` answers and `since` frames, or while the agent
/// clicks through the command after them (`trace`)
fn person(h: &mut Harness<'_, TextureCraftApp>, replies: usize, since: usize, trace: &str, did: &mut Vec<usize>) {
    let mut once = |at: usize, now: bool| {
        let first = now && !did.contains(&at);
        if first {
            did.push(at);
        }
        first
    };
    let click = |h: &Harness<'_, TextureCraftApp>, pressed: bool| {
        h.event(egui::Event::PointerMoved(CLEAR));
        h.event(egui::Event::PointerButton { pos: CLEAR, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() });
    };
    let clicking = trace.contains("step Some(1) ") || trace.contains("step Some(2) ");
    if once(0, replies == 0 && clicking) {
        println!("PERSON click mid-route at {CLEAR:?}");
        click(h, true);
        click(h, false);
    }
    if once(1, replies == 1 && since == 5) {
        println!("PERSON press and hold at {CLEAR:?}");
        click(h, true);
    }
    if once(2, replies == 2 && since == 3) {
        println!("PERSON release");
        click(h, false);
    }
    if once(3, replies == 4 && since == 3) {
        println!("PERSON adds a layer of their own");
        let _ = h.state_mut().run("layer.add.paint", json!({"name": "Person layer"}));
    }
    if once(4, replies == 5 && clicking) {
        println!("PERSON Esc mid-route");
        h.key_press(egui::Key::Escape);
    }
    if once(5, replies == 9 && since == 2) {
        println!("PERSON locks their input while the agent works");
        h.state_mut().ui.agent_lock = true;
    }
    if once(6, replies == 9 && since == 10) {
        println!("PERSON click between commands, locked");
        click(h, true);
        click(h, false);
    }
    if once(7, replies == 9 && clicking) {
        println!("PERSON click mid-route, locked");
        click(h, true);
        click(h, false);
    }
    if once(8, replies == 10 && since == 1) {
        println!("PERSON unlocks their input");
        h.state_mut().ui.agent_lock = false;
    }
    // Esc well into the drag, the row half moved
    thread_local! {
        static PRESSED_AT: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    }
    let pressing = replies == 15 && trace.contains("pressed=true");
    let pressed_at = PRESSED_AT.with(|at| {
        if pressing && at.get().is_none() {
            at.set(Some(since));
        }
        at.get()
    });
    if once(9, pressing && pressed_at.is_some_and(|at| since >= at + 8)) {
        println!("PERSON Esc mid-drag");
        h.key_press(egui::Key::Escape);
    }
}

/// The order of the active texture set's top-level layers, and how many layers the project has
fn stack_facts(app: &TextureCraftApp) -> (Vec<u64>, usize) {
    let project = &app.session.doc.project;
    let stack = project.texture_sets.get(app.session.ts()).map(|set| set.stack.iter().map(|id| id.0).collect()).unwrap_or_default();
    (stack, project.layers.len())
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    let shared = std::env::args().nth(2).as_deref() == Some("shared");
    let tour = !shared;
    let part = |n: usize, all: usize| std::env::args().nth(n).and_then(|at| at.parse::<usize>().ok()).unwrap_or(all);
    std::fs::create_dir_all(&out).unwrap();
    let dir = out.join("settings");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let session = texturecraft_engine::sample_session(512, 64).unwrap();
    let link = dir.clone();
    let mut h: Harness<'_, TextureCraftApp> = Harness::builder()
        .with_size(egui::vec2(1920.0, 1009.0))
        .with_step_dt(rig::DT)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(move |cc| {
            let mut app = TextureCraftApp::new(cc, session);
            app.ui.prefs.language = "en".into();
            let folder = link.join("files");
            std::fs::create_dir_all(&folder).unwrap();
            let agents =
                Agents::new(Some(link), "TextureCraft trial".into(), AgentSwitch::fixed(true, true), AgentSettings::default(), true, Box::new(|_, _| Ok(())));
            app.agents = Some(agents.with_default_folder(Some(folder)));
            app
        });
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    h.run_steps(20);
    let _ = h.state_mut().run("viewport.frame", json!({}));
    h.run_steps(60);
    let view = h.state().session.viewport;
    let dirt = generator_of(h.state(), GeneratorKind::Dirt);
    let all = tour_calls([view.x, view.y], dirt);
    let (from, to) = (part(3, 1).max(1), part(4, all.len()).min(all.len()));
    let calls: Vec<_> = if shared { shared_calls() } else { all.into_iter().take(to).skip(from - 1).collect() };
    // An agent's pace: the next command a moment after the answer
    let mut session = rig::start(&dir, "command.run", "id", calls, false, 30);
    let cell = std::cell::RefCell::new(&mut h);
    let mut frame = 0;
    let every = std::env::var("AP_EVERY").ok().and_then(|every| every.parse::<usize>().ok()).filter(|every| *every > 0).unwrap_or(if tour { 6 } else { 2 });
    // Every frame of the commands looked at closely: AP_CLOSE=layer.move,effect.set
    let close: Vec<String> =
        std::env::var("AP_CLOSE").map(|list| list.split(',').map(|command| format!(" {command} ")).collect()).unwrap_or_default();
    let save = |frame: usize| {
        let near = !close.is_empty() && {
            let h = cell.borrow();
            let now = h.state().agent_trace(&h.ctx);
            close.iter().any(|command| now.contains(command.trim()))
        };
        if near || frame.is_multiple_of(every) {
            let picture = image::DynamicImage::ImageRgba8(cell.borrow_mut().render().unwrap());
            picture.to_rgb8().save(out.join(format!("play-{frame:05}.jpg"))).unwrap();
        }
    };
    let mut told = 0;
    let mut trace = String::new();
    let (replies, since, mut did) = (std::cell::Cell::new(0), std::cell::Cell::new(0), Vec::new());
    let mut answers: Vec<(Option<Value>, Option<String>, (Vec<u64>, usize))> = Vec::new();
    // Each area's outcomes, counted as each step is answered
    let mut by_area: Vec<(&'static str, &'static str)> = Vec::new();
    session.run(
        || {
            let mut h = cell.borrow_mut();
            if shared {
                let now = h.state().agent_trace(&h.ctx);
                person(&mut h, replies.get(), since.get(), &now, &mut did);
            }
            h.step();
        },
        |reply| {
            if let Some((command, reply)) = reply {
                let step = from + replies.get();
                println!(
                    "REPLY f{frame:05} #{step} {command}: {}",
                    reply.as_ref().map_or_else(|e| format!("ERROR {e}"), |value| value.to_string().chars().take(160).collect())
                );
                if shared {
                    answers.push((reply.as_ref().ok().cloned(), reply.as_ref().err().cloned(), stack_facts(cell.borrow().state())));
                }
                replies.set(replies.get() + 1);
                since.set(0);
                let h = cell.borrow();
                let outcomes = h.state().agent_outcomes();
                for outcome in outcomes.iter().skip(told) {
                    println!("{} {}: {}", outcome.outcome, outcome.command, outcome.why);
                    by_area.push((area_of(step), outcome.outcome));
                }
                told = outcomes.len();
            }
            since.set(since.get() + 1);
            {
                let h = cell.borrow();
                let now = h.state().agent_trace(&h.ctx);
                if now != trace {
                    let (at, _) = pointer::now_at(&h.ctx);
                    println!("TRACE f{frame:05} pointer {at:?} {now}");
                    trace = now;
                }
            }
            save(frame);
            frame += 1;
        },
    );
    for _ in 0..45 {
        cell.borrow_mut().step();
        save(frame);
        frame += 1;
    }
    notarget(&pointer::played(&h.ctx));
    let outcomes = h.state().agent_outcomes();
    const KINDS: [&str; 7] = ["ROUTED", "NOROUTE", "MISMATCH", "QUIET", "REFUSED", "STOPPED", "RESUMED"];
    for kind in KINDS {
        println!("OUTCOME {kind} {} of {}", outcomes.iter().filter(|outcome| outcome.outcome == kind).count(), outcomes.len());
    }
    if tour {
        for (_, area) in AREAS {
            let count = |kind: &str| by_area.iter().filter(|(found, outcome)| *found == area && *outcome == kind).count();
            println!("AREA {area:15} ROUTED {:3} NOROUTE {:3} MISMATCH {:3}", count("ROUTED"), count("NOROUTE"), count("MISMATCH"));
        }
    }
    let failed = gate(h.state().agent_timings());
    if shared {
        let count = |kind: &str| outcomes.iter().filter(|outcome| outcome.outcome == kind).count();
        let answer = |i: usize| answers.get(i);
        let error = |i: usize| answer(i).is_some_and(|(_, error, _)| error.is_some());
        let facts = |i: usize| answer(i).map(|(_, _, facts)| facts.clone());
        let id = |i: usize| answer(i).and_then(|(result, ..)| result.as_ref()).and_then(|result| result["layer"].as_u64());
        let checks = [
            ("REFUSED mid-route, locked between and mid-route", count("REFUSED") >= 3),
            ("QUIET with the button held", count("QUIET") >= 1),
            ("STOPPED by Esc, then refused", count("STOPPED") >= 2),
            ("RESUMED twice", count("RESUMED") == 2),
            ("lock off again", !h.state().ui.agent_lock),
            ("agent's undo refused over the person's layer", error(4) && facts(4).map(|f| f.1) == facts(3).map(|f| f.1.saturating_add(1))),
            ("Esc mid-route leaves no half-made layer", error(5) && facts(5).map(|f| f.1) == facts(4).map(|f| f.1)),
            ("agent's own undo works", !error(11)),
            ("a new layer's id is never an undone one's", id(12).is_some() && id(14).is_some() && id(12) != id(14)),
            ("Esc mid-drag leaves the rows where they were", error(15) && facts(15).map(|f| f.0) == facts(14).map(|f| f.0)),
        ];
        for (check, ok) in checks {
            println!("SHARED {} {check}", if ok { "ok" } else { "FAIL" });
        }
    }
    // The shared scene's person stops and holds the agent on purpose: its waits are no fault
    if failed && !shared {
        std::process::exit(3);
    }
}

/// The timing gate: each pick stood under the pointer 0.3 s at least before its click and was still drawn then, and
/// no way stood 2 s with nothing given to the window. Prints each, their spread and the verdict; true when it failed.
fn gate(timings: &[texturecraft_ui_egui::agent_aim::live::Timing]) -> bool {
    for timing in timings {
        println!("{} {:5.2}s {} {:?}{}", timing.what, timing.seconds, timing.command, timing.step, if timing.drawn { "" } else { " GONE" });
    }
    let spread = |what: &str, edges: &[f64]| {
        let mut values: Vec<f64> = timings.iter().filter(|t| t.what == what).map(|t| t.seconds).collect();
        values.sort_by(f64::total_cmp);
        let mut counts = vec![0; edges.len() + 1];
        for value in &values {
            counts[edges.iter().position(|edge| value < edge).unwrap_or(edges.len())] += 1;
        }
        let at = |q: f64| values.get(((values.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0.0);
        println!("SPREAD {what} n={} min={:.2} median={:.2} max={:.2} {:?}", values.len(), at(0.0), at(0.5), at(1.0), counts);
    };
    spread("HOLD", &[0.1, 0.3, 0.5, 0.8]);
    spread("WAIT", &[0.5, 1.0, 2.0, 3.0]);
    let short = timings.iter().filter(|t| t.what == "HOLD" && t.seconds < 0.3).count();
    let gone = timings.iter().filter(|t| t.what == "HOLD" && !t.drawn).count();
    let long = timings.iter().filter(|t| t.what == "WAIT" && t.seconds >= 2.0).count();
    let failed = short + gone + long > 0;
    println!(
        "GATE {}: {short} picks under 0.3 s, {gone} picks gone before their click, {long} waits of 2 s or more",
        if failed { "FAIL" } else { "PASS" }
    );
    failed
}

/// Each command whose pointer found nothing to go to, and their count
fn notarget(log: &[pointer::Played]) {
    let missed: Vec<&pointer::Played> = log.iter().filter(|play| !play.missed.is_empty()).collect();
    for play in &missed {
        println!("NOTARGET {} missed={}", play.command, play.missed.join("; "));
    }
    println!("NOTARGET total {} of {} commands", missed.len(), log.len());
}
