//! Trial: an agent session through TextureCraft's real agent link, recorded frame by frame.
use craft_automation as automation;
#[path = "rig/mod.rs"]
mod rig;
use automation::agents::{AgentSettings, AgentSwitch};
use automation::pointer;
use egui_kittest::Harness;
use serde_json::json;
use texturecraft_ui_egui::{TextureCraftApp, agents::Agents};

/// Signs in as an agent's client does.
fn connect(addr: std::net::SocketAddr, token: &str) -> automation::client::ControlClient {
    automation::client::ControlClient::connect_challenged(addr, token).expect("signed in")
}

/// A little figure in six parts, one texture set each.
fn figure_project() -> texturecraft_engine::Session {
    use texturecraft_engine::geom::glam::Vec3;
    use texturecraft_engine::geom::{Mesh, primitives};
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
    texturecraft_engine::Session::new_project("Figure", mesh, "builtin:figure", None, 512).expect("project")
}

const TINTS: [&str; 10] = ["#B5542E", "#C9A23A", "#7A9A4A", "#3C6FA8", "#A04A6A", "#6B5A9A", "#9A4A22", "#5A8A8A", "#C97A3A", "#4A6A3A"];

/// The bulk scenes' project, built before the agent comes: in Head's texture set a Clay paint fill at the bottom,
/// twelve layers to rename above it and ten see-through tints on top. Then the agent's calls: hide six tints in one
/// call, rename the twelve one call each, instance the clay into every other set, remove four tints in one call.
fn bulk_project() -> (texturecraft_engine::Session, Vec<(&'static str, serde_json::Value)>) {
    let mut session = figure_project();
    let mut run = |command: &str, params: serde_json::Value| {
        texturecraft_engine::execute(&mut session, command, &params).unwrap_or_default()["layer"].as_u64().unwrap_or(0)
    };
    let clay = run("layer.add.fill", json!({"name": "Clay paint", "color": "#A5603A", "roughness": 0.45}));
    let mut layers = Vec::new();
    for k in 0..12 {
        let name = format!("Layer {}", k + 2);
        let id = if k % 2 == 0 {
            run("layer.add.fill", json!({"name": name, "color": TINTS[k % TINTS.len()]}))
        } else {
            run("layer.add.paint", json!({"name": name}))
        };
        if k % 2 == 0 {
            run("layer.blend", json!({"layer": id, "opacity": 0.25}));
        }
        layers.push(id);
    }
    let mut tints = Vec::new();
    for (k, color) in TINTS.iter().enumerate() {
        let id = run("layer.add.fill", json!({"name": format!("Tint {}", k + 1), "color": color}));
        run("layer.blend", json!({"layer": id, "opacity": 0.3}));
        tints.push(id);
    }
    run("layer.select", json!({"layer": tints[9]}));
    // The list shows the newest on top
    layers.reverse();
    let names = ["Base metal", "Primer", "Paint", "Chips", "Edge wear", "Rust", "Grime", "Dust", "Leaks", "Scratches", "Decal", "Highlights"];
    let mut calls = vec![("layer.visible", json!({"layers": tints[2..8].iter().rev().collect::<Vec<_>>(), "visible": false}))];
    calls.extend(layers.iter().zip(names).map(|(id, name)| ("layer.rename", json!({"layer": id, "name": name}))));
    calls.push(("layer.instantiateAll", json!({"layer": clay})));
    calls.push(("layer.remove", json!({"layers": [tints[9], tints[8], tints[5], tints[3]]})));
    (session, calls)
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    let bulk = std::env::args().nth(2).as_deref() == Some("bulk");
    let touring = std::env::args().nth(2).as_deref() == Some("tour");
    std::fs::create_dir_all(&out).unwrap();
    let dir = out.join("settings");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (session, bulk_calls) = if bulk { bulk_project() } else { (texturecraft_engine::sample_session(512, 64).unwrap(), Vec::new()) };
    let link = dir.clone();
    let mut h: Harness<'_, TextureCraftApp> = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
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
    if bulk {
        let _ = h.state_mut().run("viewport.frame", json!({}));
        h.run_steps(90);
        play(&mut h, &out, "bulk", bulk_calls, 1);
        for play in pointer::played(&h.ctx) {
            println!(
                "PLAYED {:22} label={:28} buttons={} places={} boxes={} {:.2}s #{}{}",
                play.command,
                play.label,
                play.buttons.len(),
                play.places,
                play.boxes,
                play.seconds,
                play.count,
                if play.quick { " quick" } else { "" }
            );
        }
        notarget(&pointer::played(&h.ctx));
        return;
    }
    if touring {
        tour(&mut h, &out);
        return;
    }
    let view = h.state().viewport_rect;
    let at = |x: f32, y: f32| json!([x * view.width(), y * view.height()]);
    let size = json!([view.width(), view.height()]);
    let wave: Vec<_> = (0..24).map(|i| i as f32 / 23.0).map(|t| at(0.34 + 0.32 * t, 0.46 + 0.09 * (t * 12.0).sin())).collect();
    let calls = vec![
        ("layer.add.paint", json!({"name": "Agent paint"})),
        ("tool.paint", json!({})),
        ("tool.brush", json!({"size": 22})),
        ("tool.material", json!({"channel": "baseColor", "color": "#2f7de0"})),
        ("tool.stroke", json!({"points": wave, "viewport": size})),
        ("tool.eraser", json!({})),
        ("tool.stroke", json!({"points": [at(0.47, 0.34), at(0.53, 0.62)], "viewport": size})),
    ];
    play(&mut h, &out, "play", calls, 2);
    // The person turns the model: the pointer stays on the paint it left, then goes faint behind.
    for frame in 0..60 {
        h.state_mut().session.camera.orbit(0.055, 0.0);
        h.step();
        if frame % 2 == 0 {
            shot(&mut h, &out, &format!("turn-{frame:04}"));
        }
    }
    play(&mut h, &out, "wrong", vec![("layer.remove", json!({"layer": 999_999}))], 2);
    // Commands that only change data: the pointer goes to the layer's row
    play(
        &mut h,
        &out,
        "data",
        vec![
            ("layer.blend", json!({"mode": "multiply"})),
            // Numbers drag their sliders; a turn of the view is a drag across it
            ("tool.brush", json!({"size": 70})),
            ("layer.blend", json!({"opacity": 0.4})),
            ("camera.orbit", json!({"dx": 40})),
            ("layer.visible", json!({"visible": false})),
            ("layer.visible", json!({"visible": true})),
            // A run of the same command: the pointer clicks the button once, then goes to each new layer's row
            ("layer.add.fill", json!({})),
            ("layer.add.fill", json!({})),
            ("layer.add.fill", json!({})),
            ("layer.add.fill", json!({})),
        ],
        2,
    );
    // The cases the testers saw go wrong: effects, masks, filters, duplicates, moves, swatches, views, texture sets
    let effect = {
        let project = &h.state().session.doc.project;
        project
            .layers
            .values()
            .find_map(|layer| layer.content_effects.first().or(layer.mask.as_ref().and_then(|mask| mask.effects.first())).map(|effect| effect.id.0))
    };
    let mut more = vec![
        ("layer.rename", json!({"name": "Agent renamed"})),
        ("mask.add.black", json!({})),
        ("effect.add.filter", json!({})),
        ("layer.duplicate", json!({})),
        ("layer.move", json!({"delta": -1})),
        ("tool.paint", json!({})),
        ("tool.material", json!({"channel": "baseColor", "color": "#e07a2f"})),
        ("swatch.add", json!({"color": "#e07a2f"})),
        ("swatch.remove", json!({"index": 0})),
        ("viewport.view", json!({"mode": "roughness"})),
        ("viewport.view", json!({"mode": "material"})),
        ("camera.view.front", json!({})),
        ("viewport.frame", json!({})),
        ("textureSet.select", json!({"ts": 1})),
        ("textureSet.select", json!({"ts": 0})),
        ("layer.instance", json!({"ts": 1})),
        ("layer.remove", json!({})),
    ];
    if let Some(effect) = effect {
        more.push(("effect.set", json!({"effect": effect, "visible": false})));
        more.push(("effect.set", json!({"effect": effect, "visible": true})));
        more.push(("effect.set", json!({"effect": effect, "wearLevel": 0.3})));
    }
    play(&mut h, &out, "more", more, 2);
    // As many requests at once as the link takes connections.
    let layers = |h: &mut Harness<'_, TextureCraftApp>| {
        let ctx = h.ctx.clone();
        texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "session.inspect", &json!({})).to_string().matches("\"visible\"").count()
    };
    let layers_before = layers(&mut h);
    let before = pointer::played(&h.ctx).len();
    let mut many = rig::start(&dir, "command.run", "id", (0..16).map(|_| ("layer.add.paint", json!({}))).collect(), true);
    let mut failed = 0;
    let mut steps = 0;
    many.run(
        || {
            h.step();
            steps += 1
        },
        |reply| failed += usize::from(reply.is_some_and(|(_, r)| r.is_err())),
    );
    println!("LAYERS {layers_before} -> {}", layers(&mut h));
    let log = pointer::played(&h.ctx);
    println!("QUEUE 16 at once: {failed} failed, acted out {}, {:.1} s of pointer", log.len() - before, steps as f32 * rig::DT);
    for play in &log[..before.min(log.len())] {
        println!(
            "PLAYED {:28} label={:28} buttons={} places={} {:.2}s #{}",
            play.command,
            play.label,
            play.buttons.len(),
            play.places,
            play.seconds,
            play.count
        );
    }
    notarget(&log[..before.min(log.len())]);
}

fn shot(h: &mut Harness<'_, TextureCraftApp>, out: &std::path::Path, name: &str) {
    h.render()
        .unwrap()
        .save(out.join(format!("{name}.jpg")))
        .or_else(|_| image::DynamicImage::ImageRgba8(h.render().unwrap()).to_rgb8().save(out.join(format!("{name}.jpg"))))
        .unwrap();
}

fn play(h: &mut Harness<'_, TextureCraftApp>, out: &std::path::Path, name: &str, calls: Vec<(&'static str, serde_json::Value)>, every: usize) {
    let mut session = rig::start(&out.join("settings"), "command.run", "id", calls, false);
    let h = std::cell::RefCell::new(h);
    let mut frame = 0;
    session.run(
        || h.borrow_mut().step(),
        |reply| {
            if let Some((command, reply)) = reply {
                println!("REPLY f{frame:04} {command}: {}", reply.map_or_else(|e| format!("ERROR {e}"), |_| "ok".into()));
                let (at, changed) = pointer::now_at(&h.borrow().ctx);
                let label = pointer::played(&h.borrow().ctx).last().map(|play| play.label.clone()).unwrap_or_default();
                println!("   pointer {at:?} label {label:?} last changed {changed:?}");
            }
            if frame % every == 0 {
                shot(&mut h.borrow_mut(), out, &format!("{name}-{frame:04}"));
            }
            frame += 1;
        },
    );
    for _ in 0..if every == 1 { 120 } else { 45 } {
        h.borrow_mut().step();
        if frame % every == 0 {
            shot(&mut h.borrow_mut(), out, &format!("{name}-{frame:04}"));
        }
        frame += 1;
    }
}

/// The report's steps that went wrong, each through the agent link: effects on a layer that is not selected (one in
/// a closed folder), menus, removals, points on the model, keys, settings in Properties, questions
fn tour(h: &mut Harness<'_, TextureCraftApp>, out: &std::path::Path) {
    let _ = h.state_mut().run("viewport.frame", json!({}));
    h.run_steps(60);
    let id = |value: Option<serde_json::Value>, key: &str| value.and_then(|value| value.get(key).and_then(serde_json::Value::as_u64)).unwrap_or(0);
    // A material layer's effect in another folder, before ours are made: the first effect of a layer inside a folder
    let (other, other_folder) = {
        let project = &h.state().session.doc.project;
        project
            .layers
            .values()
            .filter_map(|layer| {
                let (_, parent, _) = project.locate(layer.id)?;
                let effect = layer.content_effects.first().or(layer.mask.as_ref().and_then(|mask| mask.effects.first()))?;
                Some((effect.id.0, parent?.0))
            })
            .next()
            .unwrap_or((0, 0))
    };
    if let Some(texturecraft_engine::core::LayerKind::Group { collapsed, .. }) =
        h.state_mut().session.doc.project.layers.get_mut(&texturecraft_engine::core::LayerId(other_folder)).map(|layer| &mut layer.kind)
    {
        *collapsed = true;
    }
    let app = h.state_mut();
    let folder = id(app.run("layer.add.group", json!({"name": "Agent test"})), "layer");
    let paint = id(app.run("layer.add.paint", json!({"name": "AT paint"})), "layer");
    let fill = id(app.run("layer.add.fill", json!({"name": "AT fill", "color": "#7a9a4a"})), "layer");
    let _ = app.run("layer.move", json!({"layer": paint, "above": folder, "inside": true}));
    let _ = app.run("layer.move", json!({"layer": fill, "above": folder, "inside": true}));
    let blur = id(app.run("effect.add.filter", json!({"layer": fill, "target": "content", "name": "AT blur", "filter": "blur"})), "effect");
    let levels = id(app.run("effect.add.levels", json!({"layer": fill, "target": "content", "name": "AT levels"})), "effect");
    let spare = id(app.run("effect.add.anchor", json!({"layer": fill, "target": "content", "name": "AT anchor"})), "effect");
    let _ = app.run("layer.select", json!({"layer": paint}));
    h.run_steps(30);
    println!("TOUR folder={folder} paint={paint} fill={fill} blur={blur} levels={levels} anchor={spare} other={other} in folder {other_folder}");
    let view = h.state().viewport_rect;
    let size = json!([view.width(), view.height()]);
    let (cx, cy) = (view.width() * 0.5, view.height() * 0.5);
    let calls = vec![
        ("textureSet.visible", json!({"ts": 0, "visible": false})),
        ("textureSet.visible", json!({"ts": 0, "visible": true})),
        ("textureSet.visibility", json!({"mode": "solo"})),
        ("textureSet.visibility", json!({"mode": "showAll"})),
        ("textureSet.rename", json!({"ts": 0, "name": "Ball agent"})),
        ("textureSet.rename", json!({"ts": 0, "reset": true})),
        ("textureSet.settings", json!({"ts": 0, "description": "agent test"})),
        ("layer.select", json!({"layer": fill})),
        ("layer.select", json!({"layer": paint, "toggle": true})),
        ("layer.select", json!({"all": true})),
        ("layer.select", json!({"layer": fill})),
        ("layer.colorTag", json!({"layer": fill, "tag": 2})),
        ("layer.move", json!({"layer": paint, "above": fill})),
        ("layer.duplicate", json!({"layer": paint})),
        ("layer.blend", json!({"layer": fill, "channel": "roughness", "opacity": 0.5})),
        ("layer.blend", json!({"layer": fill, "channel": "all", "opacity": 0.8})),
        ("effect.add.levels", json!({"layer": fill, "target": "content", "name": "AT levels 2"})),
        ("effect.add.paint", json!({"layer": paint, "target": "content"})),
        ("mask.smart.apply", json!({"layer": paint, "name": "edge_wear"})),
        ("material.apply", json!({"material": "steel_painted_worn"})),
        ("layer.copy", json!({"layer": fill})),
        ("layer.paste", json!({})),
        ("layer.remove", json!({})),
        ("layer.instantiateAll", json!({"layer": fill, "copy": true})),
        ("mask.add.white", json!({"layer": fill})),
        ("mask.invert", json!({"layer": fill})),
        ("mask.toggle", json!({"layer": fill, "enabled": false})),
        ("mask.toggle", json!({"layer": fill, "enabled": true})),
        ("layer.set", json!({"layer": fill, "heightMask": {"enabled": true}})),
        ("mask.remove", json!({"layer": fill})),
        ("layer.fill.set", json!({"layer": fill, "channel": "roughness", "value": 0.3})),
        ("layer.fill.projection", json!({"layer": fill, "projection": "triplanar"})),
        ("layer.fill.resetProjection", json!({"layer": fill})),
        ("layer.fill.copyChannel", json!({"layer": fill, "from": "roughness", "to": "metallic"})),
        ("layer.fill.material", json!({"layer": fill, "material": "copper"})),
        ("folder.contents.set", json!({"layer": folder, "scale": 2})),
        ("folder.contents.reset", json!({"layer": folder})),
        ("folder.randomizeSeeds", json!({"layer": folder})),
        ("effect.set", json!({"effect": blur, "visible": false})),
        ("effect.set", json!({"effect": blur, "opacity": 0.5})),
        ("effect.moveDown", json!({"effect": levels})),
        ("effect.duplicate", json!({"effect": blur})),
        ("effect.remove", json!({"effect": spare})),
        ("effect.copy", json!({"effect": levels})),
        ("effect.blending.modeToEveryChannel", json!({"effect": levels})),
        ("effect.blending.copy", json!({"effect": levels})),
        ("effect.set", json!({"effect": other, "visible": false})),
        ("effect.set", json!({"effect": other, "visible": true})),
        ("effect.set", json!({"effect": other, "opacity": 0.6})),
        ("layer.select", json!({"layer": paint})),
        ("tool.select", json!({"tool": "paint"})),
        ("brush.preset.apply", json!({"preset": "basic_hard"})),
        ("tool.brush", json!({"flow": 60, "hardness": 80})),
        ("tool.material", json!({"channel": "baseColor", "color": "#d02020"})),
        ("tool.material", json!({"channel": "roughness", "value": 0.2})),
        ("swatch.add", json!({"color": "#2080e0"})),
        ("swatch.remove", json!({"index": 0})),
        ("tool.material", json!({"channel": "baseColor", "solo": true})),
        ("tool.select", json!({"tool": "polygonFill"})),
        ("tool.fillMode", json!({"mode": "triangle"})),
        ("tool.select", json!({"tool": "clone"})),
        ("tool.cloneSource", json!({"x": cx, "y": cy, "viewport": size})),
        ("tool.select", json!({"tool": "paint"})),
        ("layer.pickAt", json!({"x": cx, "y": cy, "viewport": size})),
        ("layer.layersAt", json!({"x": cx, "y": cy, "viewport": size})),
        ("view.solo", json!({"layer": fill})),
        ("view.solo", json!({"layer": null})),
        ("viewport.quickMask", json!({"enabled": true})),
        ("viewport.quickMask.invert", json!({})),
        ("viewport.quickMask.clear", json!({})),
        ("viewport.quickMask", json!({"enabled": false})),
        ("camera.view.back", json!({})),
        ("camera.orthographic", json!({})),
        ("camera.perspective", json!({})),
        ("camera.rotation.free", json!({})),
        ("camera.rotation.constrained", json!({})),
        ("camera.add", json!({})),
        ("camera.select", json!({})),
        ("camera.bookmark1", json!({})),
        ("tool.select", json!({"tool": "colorPicker"})),
        ("tool.click", json!({"x": cx, "y": cy, "viewport": size})),
        ("viewport.frame", json!({})),
        ("edit.undo", json!({})),
        ("edit.redo", json!({})),
        ("viewport.view", json!({"mode": "uvChecker"})),
        ("viewport.view", json!({"mode": "material"})),
        ("layer.remove", json!({"layer": folder})),
    ];
    play(h, out, "tour", calls, 3);
    for play in pointer::played(&h.ctx) {
        println!(
            "PLAYED {:28} label={:52} buttons={} places={} {:.2}s #{}",
            play.command,
            play.label,
            play.buttons.len(),
            play.places,
            play.seconds,
            play.count
        );
    }
    notarget(&pointer::played(&h.ctx));
}

/// Each command whose pointer found nothing to go to (it stayed put instead of going somewhere else), and their count:
/// the line to count in every recording
fn notarget(log: &[pointer::Played]) {
    let missed: Vec<&pointer::Played> = log.iter().filter(|play| !play.missed.is_empty()).collect();
    for play in &missed {
        println!("NOTARGET {} label={} missed={}", play.command, play.label, play.missed.join("; "));
    }
    println!("NOTARGET total {} of {} commands", missed.len(), log.len());
}
