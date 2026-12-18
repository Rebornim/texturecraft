//! The color space a fill reads an image in (`layer.fill.set {colorSpace}`)

use std::sync::Arc;

use serde_json::{Value, json};
use texturecraft_engine::compose::ImageRes;
use texturecraft_engine::core::{Channel, EffectKind, ImageColorSpace, LayerId, LayerKind, Source};
use texturecraft_engine::formats::mcmat::mesh_map_png;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::texel::{ColorSpace, srgb_to_linear};
use texturecraft_engine::{Session, execute};

const STORED: [f32; 3] = [0.6, 0.4, 0.5];
const PHOTO: &str = "photo.png";
const FLOAT: &str = "light.exr";
const TOLERANCE: f32 = 2e-3;

/// A fill layer in a project with an sRGB file and a float image, both one flat [`STORED`] color
fn session() -> (Session, LayerId) {
    let mut session = Session::new_project("t", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap();
    let photo = mesh_map_png(4, 3, &STORED.repeat(16)).unwrap();
    session.doc.resources.insert(PHOTO.into(), Arc::new(photo));
    session.sync_images();
    let [red, green, blue] = STORED;
    session.doc.resources.insert(FLOAT.into(), Arc::new(b"decoded already".to_vec()));
    session.images.insert(FLOAT.into(), Arc::new(ImageRes::new(4, 4, vec![[red, green, blue, 1.0]; 16], false)));

    let layer = LayerId(execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    (session, layer)
}

fn set(session: &mut Session, params: Value) -> texturecraft_engine::Result<Value> {
    execute(session, "layer.fill.set", &params)
}

fn composited(session: &mut Session, channel: Channel) -> [f32; 3] {
    session.update();
    let value = session.caches[0].composite.value(channel, 64, 64);
    [value[0], value[1], value[2]]
}

fn assert_close(actual: [f32; 3], expected: [f32; 3], what: &str) {
    assert!(actual.iter().zip(expected).all(|(a, b)| (a - b).abs() < TOLERANCE), "{what}: {actual:?}, expected {expected:?}");
}

fn source(session: &Session, layer: LayerId, channel: Channel) -> Source {
    match &session.doc.project.layer(layer).unwrap().kind {
        LayerKind::Fill(fill) => fill.source(channel),
        other => panic!("not a fill: {other:?}"),
    }
}

#[test]
fn an_images_color_space_changes_its_composite() {
    let (mut s, _) = session();
    let decoded = STORED.map(srgb_to_linear);
    let from = |space: ColorSpace| space.to_linear_rec709(STORED);

    for (image, automatic) in [(PHOTO, decoded), (FLOAT, STORED)] {
        set(&mut s, json!({"channel": "baseColor", "image": image})).unwrap();

        assert_close(composited(&mut s, Channel::BaseColor), automatic, "an image without a choice");

        let cases = [
            ("raw", STORED),
            ("sRGB", decoded),
            ("Linear Rec.709", STORED),
            ("ACEScg", from(ColorSpace::AcesCg)),
            ("ACES2065-1", from(ColorSpace::Aces2065)),
            ("auto", automatic),
        ];
        for (space, expected) in cases {
            set(&mut s, json!({"channel": "baseColor", "colorSpace": space})).unwrap();

            assert_close(composited(&mut s, Channel::BaseColor), expected, &format!("{image} as {space}"));
        }
    }

    // A gray is the image's luminance: as stored, or of its decoded colors
    let gray = |rgb: [f32; 3]| [rgb[0] * 0.3 + rgb[1] * 0.59 + rgb[2] * 0.11; 3];
    set(&mut s, json!({"channel": "roughness", "image": PHOTO})).unwrap();

    assert_close([composited(&mut s, Channel::Roughness)[0]; 3], gray(STORED), "data is never decoded by itself");

    set(&mut s, json!({"channel": "roughness", "colorSpace": "sRGB"})).unwrap();

    assert_close([composited(&mut s, Channel::Roughness)[0]; 3], gray(decoded), "data set to sRGB");
}

#[test]
fn color_space_is_checked_and_undone() {
    let (mut s, layer) = session();
    set(&mut s, json!({"channel": "baseColor", "image": PHOTO})).unwrap();
    set(&mut s, json!({"channel": "normal", "image": PHOTO})).unwrap();
    set(&mut s, json!({"channel": "metallic", "image": PHOTO})).unwrap();
    set(&mut s, json!({"channel": "roughness", "value": 0.5})).unwrap();
    let steps = s.history_labels();

    for refused in [
        json!({"channel": "normal", "colorSpace": "raw"}),
        json!({"channel": "metallic", "colorSpace": "ACEScg"}),
        json!({"channel": "baseColor", "colorSpace": "no such space"}),
        json!({"channel": "baseColor", "colorSpace": 3}),
        json!({"channel": "roughness", "colorSpace": "raw"}),
        json!({"channel": "baseColor", "value": 0.5, "colorSpace": "raw"}),
        json!({"channel": "baseColor", "colorSpace": "auto"}),
    ] {
        let automatic = refused["colorSpace"] == "auto";
        assert_eq!(set(&mut s, refused.clone()).is_ok(), automatic, "{refused}");
        assert_eq!(s.history_labels(), steps, "{refused} adds no undo step");
    }

    set(&mut s, json!({"channel": "baseColor", "colorSpace": "raw"})).unwrap();

    assert_eq!(s.history_labels().len(), steps.len() + 1);
    assert_eq!(source(&s, layer, Channel::BaseColor).color_space(), Some(ImageColorSpace::Raw));
    let inspected = execute(&mut s, "project.inspect", &Value::Null).unwrap().to_string();
    assert!(inspected.contains(r#""colorSpace":"raw""#), "{inspected}");

    execute(&mut s, "edit.undo", &Value::Null).unwrap();

    assert_eq!(source(&s, layer, Channel::BaseColor).color_space(), Some(ImageColorSpace::Auto));

    // A copy keeps the space where the other channel offers it, and another image starts over
    set(&mut s, json!({"channel": "baseColor", "colorSpace": "ACEScg"})).unwrap();
    let copy = |s: &mut Session, to: &str| execute(s, "layer.fill.copyChannel", &json!({"from": "baseColor", "to": to})).unwrap();
    copy(&mut s, "emissive");
    copy(&mut s, "roughness");

    assert_eq!(source(&s, layer, Channel::Emissive).color_space(), Some(ImageColorSpace::AcesCg));
    assert_eq!(source(&s, layer, Channel::Roughness).color_space(), Some(ImageColorSpace::Auto));

    set(&mut s, json!({"channel": "baseColor", "image": FLOAT})).unwrap();

    assert_eq!(source(&s, layer, Channel::BaseColor).color_space(), Some(ImageColorSpace::Auto));
}

#[test]
fn fill_effects_take_a_color_space_and_image_inputs_do_not() {
    let (mut s, layer) = session();
    let add = |s: &mut Session, target: &str| execute(s, "effect.add.fill", &json!({"layer": layer.0, "target": target})).unwrap()["effect"].as_u64().unwrap();
    let (content, mask) = (add(&mut s, "content"), add(&mut s, "mask"));
    set(&mut s, json!({"effect": content, "channel": "baseColor", "image": PHOTO})).unwrap();
    set(&mut s, json!({"effect": content, "channel": "baseColor", "colorSpace": "ACEScg"})).unwrap();

    set(&mut s, json!({"effect": mask, "image": PHOTO})).unwrap();
    set(&mut s, json!({"effect": mask, "colorSpace": "sRGB"})).unwrap();
    let steps = s.history_labels();
    set(&mut s, json!({"effect": mask, "colorSpace": "sRGB"})).unwrap();

    assert_eq!(s.history_labels(), steps, "the space it already has adds no undo step");
    assert!(set(&mut s, json!({"effect": mask, "colorSpace": "ACEScg"})).is_err());

    let kind = |s: &Session, effect: u64| s.doc.project.effect(LayerId(effect)).unwrap().1.kind.clone();
    let EffectKind::Material(fill) = kind(&s, content) else { panic!("not a content fill") };
    assert_eq!(fill.source(Channel::BaseColor).color_space(), Some(ImageColorSpace::AcesCg));
    let EffectKind::Fill { source, .. } = kind(&s, mask) else { panic!("not a mask fill") };
    assert_eq!(source.color_space(), Some(ImageColorSpace::Srgb));

    // The choice is saved, and a fill that never had one saves as before
    let saved = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();
    assert_eq!(kind(&saved, mask), kind(&s, mask));
    assert_eq!(kind(&saved, content), kind(&s, content));
    assert!(serde_json::to_value(Source::image(PHOTO)).unwrap()["Image"].get("color_space").is_none());

    let filter = crate::filter_support::add_filter(&mut s, json!({"filter": "bevelSmooth"})).0;
    let error = set(&mut s, json!({"effect": filter, "input": "distanceMap", "image": PHOTO, "colorSpace": "sRGB"})).unwrap_err();
    assert!(error.to_string().contains("colorSpace"), "{error}");
}
