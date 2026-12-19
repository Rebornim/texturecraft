//! Library assets dropped as new layers and masks: where they land, one undo step each, and nothing changed by a refused drop

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, EffectKind, LayerId, LayerKind, MaskBackground, Source};
use texturecraft_engine::fill_alpha::resource_name;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::paint::alphas;
use texturecraft_engine::{Session, StackTarget, execute};

const PICTURE: &str = "picture.png";
const SIZE: u32 = 128;

fn session() -> Session {
    // The mesh a reopened project gets, so patterns that follow the surface compare
    let mut s = Session::new_project("t", primitives::builtin("sphere").unwrap(), "builtin:sphere", None, SIZE).unwrap();
    let mut png = Vec::new();
    image::RgbaImage::from_fn(8, 8, |x, y| image::Rgba([(x * 30) as u8, (y * 30) as u8, 90, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    s.import_resource_bytes(PICTURE, png).unwrap();
    s
}

fn run(s: &mut Session, command: &str, params: Value) -> LayerId {
    LayerId(execute(s, command, &params).unwrap()["layer"].as_u64().unwrap())
}

fn stack(s: &Session) -> Vec<LayerId> {
    s.doc.project.texture_sets[s.ts()].stack.clone()
}

/// What a refused command must leave as it was
fn state(s: &Session) -> impl PartialEq + std::fmt::Debug + use<> {
    let images: Vec<String> = s.images.keys().cloned().collect();
    (s.doc.project.clone(), s.selected_layers(), s.target, s.history_labels(), images)
}

#[test]
fn a_picture_lands_where_it_is_placed() {
    let mut s = session();
    let base = stack(&s);
    let folder = run(&mut s, "layer.add.group", json!({}));
    let child = run(&mut s, "layer.add.paint", json!({}));
    let top = run(&mut s, "layer.add.image", json!({"name": PICTURE, "top": true}));

    assert_eq!(s.doc.project.layers[&folder].children(), [child]);
    assert_eq!(stack(&s), [base.clone(), vec![folder, top]].concat());

    for channel in ["roughness", "mask"] {
        let before = s.doc.project.clone();
        let steps = s.history_labels().len();
        let at = |s: &mut Session, place: Value| {
            let mut params = json!({"name": PICTURE, "channel": channel});
            params.as_object_mut().unwrap().extend(place.as_object().unwrap().clone());
            run(s, "layer.add.image", params)
        };

        let above = at(&mut s, json!({"above": folder.0}));
        assert_eq!(stack(&s), [base.clone(), vec![folder, above, top]].concat());
        assert_eq!(s.selected_layer(), Some(above));
        assert_eq!(s.history_labels().len(), steps + 1, "one undo step");
        s.undo().unwrap();
        assert_eq!(s.doc.project.layers, before.layers, "undo takes the whole drop back");

        let inside = at(&mut s, json!({"above": folder.0, "inside": true}));
        assert_eq!(s.doc.project.layers[&folder].children(), [child, inside]);
        s.undo().unwrap();

        let below_child = at(&mut s, json!({"below": child.0}));
        assert_eq!(s.doc.project.layers[&folder].children(), [below_child, child], "below the folder's bottom layer stays in the folder");
        s.undo().unwrap();

        let below = at(&mut s, json!({"below": base[0].0}));
        assert_eq!(stack(&s).first(), Some(&below), "below the bottom layer");
        s.undo().unwrap();

        let index = at(&mut s, json!({"index": 0}));
        assert_eq!(stack(&s).first(), Some(&index));
        s.undo().unwrap();
    }
}

#[test]
fn a_picture_fills_a_channel_or_masks_the_layer() {
    let mut s = session();
    let fill = run(&mut s, "layer.add.image", json!({"name": PICTURE, "channel": "roughness", "top": true}));
    let layer = &s.doc.project.layers[&fill];

    assert_eq!(layer.name, "picture 1", "named after the file");
    assert!(layer.mask.is_none() && layer.channels.keys().eq([&Channel::Roughness]));
    assert!(matches!(&layer.kind, LayerKind::Fill(fill) if matches!(&fill.sources[&Channel::Roughness], Source::Image { name, .. } if name == PICTURE)));

    let added = execute(&mut s, "layer.add.image", &json!({"name": PICTURE, "channel": "mask"})).unwrap();
    let layer = &s.doc.project.layers[&LayerId(added["layer"].as_u64().unwrap())];
    let mask = layer.mask.as_ref().unwrap();

    assert_eq!(mask.background, MaskBackground::Black);
    assert_eq!(s.target, StackTarget::Effect(mask.effects[0].id));
    assert_eq!(added["maskEffect"], json!(mask.effects[0].id.0));
    assert!(matches!(&mask.effects[0].kind, EffectKind::Fill { source: Source::Image { name, .. }, .. } if name == PICTURE));
    assert!(layer.channels.len() > 1, "the layer behind the mask has every channel of the set");
}

#[test]
fn a_refused_drop_changes_nothing() {
    let mut s = session();
    let a = run(&mut s, "layer.add.paint", json!({}));
    let b = run(&mut s, "layer.add.paint", json!({}));
    execute(&mut s, "layer.select", &json!({"layers": [a.0, b.0], "layer": b.0})).unwrap();
    let before = state(&s);
    let refused = [
        ("layer.add.image", json!({"name": PICTURE, "above": 9999})),
        ("layer.add.image", json!({"alpha": "scratches", "below": 9999})),
        ("layer.add.image", json!({"name": PICTURE, "alpha": "scratches"})),
        ("layer.add.image", json!({"alpha": "no such alpha"})),
        ("layer.add.image", json!({"name": PICTURE, "channel": "sheenColor", "top": true})),
        ("layer.add.smartMask", json!({"name": "edge_wear", "above": 9999})),
        ("layer.add.smartMask", json!({"name": "no such mask"})),
        ("layer.add.smartMask", json!({"path": "/no/such/file.tcmask"})),
        ("layer.add.smartMask", json!({})),
        ("mask.add.filter", json!({"layer": a.0})),
        ("mask.add.filter", json!({"layer": a.0, "filter": "none"})),
        ("mask.add.filter", json!({"layer": a.0, "filter": "matFinishRaw"})),
        ("mask.add.filter", json!({"layer": a.0, "filter": "heightToNormal"})),
    ];

    for (command, params) in refused {
        assert!(execute(&mut s, command, &params).is_err(), "{command} {params}");
        assert_eq!(state(&s), before, "{command} {params}");
    }
}

#[test]
fn an_alphas_picture_comes_and_goes_with_its_layer() {
    let mut s = session();
    let image = resource_name(alphas::find("scratches").unwrap());
    let added = run(&mut s, "layer.add.image", json!({"alpha": "scratches", "channel": "mask", "top": true}));

    assert!(s.doc.resources.contains_key(&image) && s.images.contains_key(&image));
    assert!(s.doc.project.layers[&added].mask.is_some());

    s.undo().unwrap();
    assert!(!s.doc.resources.contains_key(&image), "one undo takes the alpha's picture too");

    // Inside the deepest folder there is no room, which shows only after the picture is in the project
    s.sync_images();
    let mut deepest = run(&mut s, "layer.add.group", json!({}));
    while let Ok(folder) = execute(&mut s, "layer.add.group", &json!({})) {
        deepest = LayerId(folder["layer"].as_u64().unwrap());
    }
    let before = state(&s);

    assert!(execute(&mut s, "layer.add.image", &json!({"alpha": "scratches", "above": deepest.0, "inside": true})).is_err());
    assert_eq!(state(&s), before, "the refused alpha leaves no picture behind");
}

#[test]
fn a_smart_mask_gets_its_own_fill_layer() {
    let mut s = session();
    let bottom = stack(&s)[0];
    let steps = s.history_labels().len();
    let built_in = run(&mut s, "layer.add.smartMask", json!({"name": "edge_wear", "below": bottom.0}));

    assert_eq!(s.history_labels().len(), steps + 1, "one undo step");
    assert_eq!((stack(&s)[0], s.selected_layer(), s.target), (built_in, Some(built_in), StackTarget::Mask));

    let layer = &s.doc.project.layers[&built_in];
    assert!(matches!(layer.kind, LayerKind::Fill(_)) && !layer.mask.as_ref().unwrap().effects.is_empty());

    // The same mask saved to a file, with a picture it reads
    execute(&mut s, "mask.add.bitmap", &json!({"layer": built_in.0, "image": PICTURE})).unwrap();
    let kinds = |s: &Session, layer: LayerId| -> Vec<EffectKind> {
        s.doc.project.layers[&layer].mask.as_ref().unwrap().effects.iter().map(|effect| effect.kind.clone()).collect()
    };
    let expected = kinds(&s, built_in);
    let path = std::env::temp_dir().join(format!("tc-layer-assets-{}.tcmask", std::process::id()));
    std::fs::write(&path, s.smart_mask_bytes(built_in, "Worn").unwrap()).unwrap();

    let mut other = Session::new_project("t", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, SIZE).unwrap();
    let from_file = run(&mut other, "layer.add.smartMask", json!({"path": path.display().to_string(), "top": true}));
    std::fs::remove_file(&path).unwrap();

    assert_eq!(stack(&other).last(), Some(&from_file));
    assert_eq!(kinds(&other, from_file), expected);
    assert!(other.images.contains_key(PICTURE), "the picture the mask reads is decoded");

    other.undo().unwrap();
    assert!(!other.doc.resources.contains_key(PICTURE), "one undo takes the layer and its picture");
}

#[test]
fn a_filter_starts_a_mask() {
    let mut s = session();
    let source = run(&mut s, "layer.add.fill", json!({}));
    let steps = s.history_labels().len();
    let effect =
        LayerId(execute(&mut s, "mask.add.filter", &json!({"layer": source.0, "filter": "blur", "name": "Soft"})).unwrap()["effect"].as_u64().unwrap());

    assert_eq!((s.history_labels().len(), s.target), (steps + 1, StackTarget::Effect(effect)));
    let mask = s.doc.project.layers[&source].mask.clone().unwrap();
    assert_eq!((mask.background, mask.effects[0].name.as_str()), (MaskBackground::White, "Soft"));

    // An instance gets its own mask and leaves its source's alone
    let instance = run(&mut s, "layer.instance", json!({"layer": source.0}));
    execute(&mut s, "mask.add.filter", &json!({"layer": instance.0, "filter": "invert"})).unwrap();

    assert_eq!(s.doc.project.layers[&source].mask.as_ref(), Some(&mask));
    assert_eq!(s.doc.project.layers[&instance].mask.as_ref().map(|mask| mask.effects.len()), Some(1));
}

#[test]
fn a_target_in_another_texture_set_is_refused() {
    let mut s = Session::new_project("t", primitives::material_ball(), "builtin:material_ball", None, SIZE).unwrap();
    let other = s.doc.project.texture_sets.iter().enumerate().find(|(ts, _)| *ts != s.ts()).map(|(_, set)| set.stack[0]).unwrap();
    let before = state(&s);

    for command in ["layer.add.image", "layer.add.smartMask"] {
        for place in ["above", "below"] {
            let mut params = if command == "layer.add.image" { json!({"alpha": "scratches"}) } else { json!({"name": "edge_wear"}) };
            params[place] = json!(other.0);
            assert!(execute(&mut s, command, &params).is_err(), "{command} {place}");
            assert_eq!(state(&s), before, "{command} {place}");
        }
    }
}

#[test]
fn dropped_layers_survive_save_and_load() {
    let mut s = session();
    let base = stack(&s)[0];
    run(&mut s, "layer.add.image", json!({"name": PICTURE, "channel": "baseColor", "above": base.0}));
    run(&mut s, "layer.add.image", json!({"alpha": "scratches", "channel": "mask", "top": true}));
    let smart = run(&mut s, "layer.add.smartMask", json!({"name": "grunge", "top": true}));
    execute(&mut s, "mask.add.filter", &json!({"layer": smart.0, "filter": "invert"})).unwrap();
    let mut reopened = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();

    assert_eq!(reopened.doc.project.layers, s.doc.project.layers);
    assert_eq!(base_color(&mut reopened), base_color(&mut s));
}

/// The composited base colour at every texel
fn base_color(s: &mut Session) -> Vec<[f32; 3]> {
    s.update();
    let composite = &s.caches[0].composite;
    (0..composite.height).flat_map(|y| (0..composite.resolution).map(move |x| composite.value(Channel::BaseColor, x, y))).collect()
}
