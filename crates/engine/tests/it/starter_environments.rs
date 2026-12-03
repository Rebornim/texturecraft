//! Starter folder environments: saved by name only, a missing file reported on open, the image lights exports
//! Registered here (process-wide): Studio Small 08, Hangar Interior; Kloofendal 48d Partly Cloudy (Pure Sky) stays unloaded

use std::path::Path;

use serde_json::json;
use texturecraft_engine::core::Channel;
use texturecraft_engine::core::starter_environment::StarterEnvironment;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::starter_environment_loader::environment_path;
use texturecraft_engine::{Session, execute};

use crate::filter_support::{SIZE, add_filter};

fn session() -> Session {
    Session::new_project("t", primitives::plane(2.0, 2), "builtin:plane", None, SIZE).unwrap()
}

/// Writes starter environment `name`'s file into folder `dir`: a sky of one colour
fn write_starter(dir: &Path, name: &str, rgb: [f32; 3]) {
    let path = environment_path(dir, StarterEnvironment::find(name).unwrap());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let sky = image::Rgb32FImage::from_pixel(16, 8, image::Rgb(rgb));
    image::DynamicImage::ImageRgb32F(sky).save_with_format(path, image::ImageFormat::Hdr).unwrap();
}

/// A project keeps a starter environment by name: reopened it shows the same one and holds no image of it
#[test]
fn starter_environment_name_round_trips_without_embedding() {
    let dir = tempfile::tempdir().unwrap();
    write_starter(dir.path(), "Studio Small 08", [1.0; 3]);
    let mut s = session();
    s.starter_dir = Some(dir.path().to_path_buf());
    let resources_before = s.doc.resources.len();
    execute(&mut s, "display.set", &json!({"environment": "Studio Small 08"})).unwrap();

    let bytes = s.to_project_bytes().unwrap();
    let reopened = Session::from_project_bytes(&bytes).unwrap();

    assert_eq!(reopened.doc.project.display.environment, "Studio Small 08");
    assert_eq!(reopened.doc.resources.len(), resources_before, "the image is not saved into the project");
}

/// Opening a project whose starter environment isn't installed opens it and says which drawn environment shows
#[test]
fn project_with_missing_starter_environment_warns_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sky.tcraft");
    let mut s = session();
    execute(&mut s, "display.set", &json!({"environment": "Kloofendal 48d Partly Cloudy (Pure Sky)"})).unwrap();
    std::fs::write(&path, s.to_project_bytes().unwrap()).unwrap();

    let reply = execute(&mut s, "file.open", &json!({"path": path.to_str().unwrap()})).unwrap();

    assert_eq!(s.doc.project.display.environment, "Kloofendal 48d Partly Cloudy (Pure Sky)");
    assert!(reply["warning"].as_str().is_some_and(|warning| warning.contains("Overcast")), "{reply}");
}

/// Baked Lighting Environment lights the base colour with the starter image, not its drawn stand-in
#[test]
fn export_lit_with_starter_environment_uses_its_light() {
    let dir = tempfile::tempdir().unwrap();
    write_starter(dir.path(), "Hangar Interior", [0.05, 0.05, 2.0]);
    let mut s = session();
    execute(&mut s, "layer.add.fill", &json!({"color": [0.5, 0.5, 0.5]})).unwrap();
    add_filter(&mut s, json!({"filter": "bakedLightingEnvironment"}));
    let center = |s: &mut Session| {
        s.update();
        s.caches[0].composite.value(Channel::BaseColor, SIZE / 2, SIZE / 2)
    };
    execute(&mut s, "display.set", &json!({"environment": "Warehouse"})).unwrap();
    let stand_in = center(&mut s);

    s.starter_dir = Some(dir.path().to_path_buf());
    execute(&mut s, "display.set", &json!({"environment": "Hangar Interior"})).unwrap();
    let lit = center(&mut s);

    assert!(lit[2] > lit[0] * 4.0, "the blue sky lights it blue: {lit:?}");
    assert!(stand_in[2] < stand_in[0] * 4.0, "the drawn stand-in does not: {stand_in:?}");
}
