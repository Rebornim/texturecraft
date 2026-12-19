use serde_json::{Value, json};
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn base_color(s: &mut Session) -> Vec<[f32; 3]> {
    s.update();
    let composite = &s.caches[0].composite;
    (0..composite.height).flat_map(|y| (0..composite.resolution).map(move |x| composite.value(Channel::BaseColor, x, y))).collect()
}

fn worst(a: &[[f32; 3]], b: &[[f32; 3]]) -> (f32, usize) {
    let each: Vec<f32> = a.iter().zip(b).map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)).collect();
    (each.iter().copied().fold(0.0, f32::max), each.iter().filter(|d| **d > 1e-6).count())
}

#[test]
fn reload_probe() {
    let cases: Vec<(&str, Vec<(&str, Value)>)> = vec![
        ("plain fill", vec![("layer.add.fill", json!({"color": [0.5, 0.2, 0.1]}))]),
        ("image fill", vec![("layer.add.image", json!({"name": "picture.png"}))]),
        ("bitmap mask", vec![("layer.add.fill", json!({"color": [0.5, 0.2, 0.1]})), ("mask.add.bitmap", json!({"alpha": "scratches"}))]),
        ("smart mask", vec![("layer.add.fill", json!({"color": [0.5, 0.2, 0.1]})), ("mask.smart.apply", json!({"name": "grunge"}))]),
        ("smart mask + invert", vec![("layer.add.fill", json!({"color": [0.5, 0.2, 0.1]})), ("mask.smart.apply", json!({"name": "grunge"})), ("effect.add.filter", json!({"target": "mask", "filter": "invert"}))]),
    ];
    for (name, commands) in cases {
        let mut s = Session::new_project("t", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap();
        let mut png = Vec::new();
        image::RgbaImage::from_fn(8, 8, |x, y| image::Rgba([(x * 30) as u8, (y * 30) as u8, 90, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        s.import_resource_bytes("picture.png", png).unwrap();
        for (command, params) in commands {
            execute(&mut s, command, &params).unwrap();
        }
        let bytes = s.to_project_bytes().unwrap();
        let first = base_color(&mut s);
        let mut a = Session::from_project_bytes(&bytes).unwrap();
        let mut b = Session::from_project_bytes(&bytes).unwrap();
        let (a, b) = (base_color(&mut a), base_color(&mut b));
        println!("PROBE {name}: original vs reopened {:?}, reopened vs reopened {:?}", worst(&first, &a), worst(&a, &b));
    }
}
