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

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    std::fs::create_dir_all(&out).unwrap();
    let dir = out.join("settings");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let session = texturecraft_engine::sample_session(512, 64).unwrap();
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
    h.run_steps(20);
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
    play(&mut h, &out, "play", calls);
    // The person turns the model: the pointer stays on the paint it left, then goes faint behind.
    for frame in 0..60 {
        h.state_mut().session.camera.orbit(0.055, 0.0);
        h.step();
        if frame % 2 == 0 {
            shot(&mut h, &out, &format!("turn-{frame:04}"));
        }
    }
    play(&mut h, &out, "wrong", vec![("layer.remove", json!({"layer": 999_999}))]);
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
    play(&mut h, &out, "more", more);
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
}

fn shot(h: &mut Harness<'_, TextureCraftApp>, out: &std::path::Path, name: &str) {
    h.render()
        .unwrap()
        .save(out.join(format!("{name}.jpg")))
        .or_else(|_| image::DynamicImage::ImageRgba8(h.render().unwrap()).to_rgb8().save(out.join(format!("{name}.jpg"))))
        .unwrap();
}

fn play(h: &mut Harness<'_, TextureCraftApp>, out: &std::path::Path, name: &str, calls: Vec<(&'static str, serde_json::Value)>) {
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
            if frame % 2 == 0 {
                shot(&mut h.borrow_mut(), out, &format!("{name}-{frame:04}"));
            }
            frame += 1;
        },
    );
    for _ in 0..45 {
        h.borrow_mut().step();
        if frame % 2 == 0 {
            shot(&mut h.borrow_mut(), out, &format!("{name}-{frame:04}"));
        }
        frame += 1;
    }
}
