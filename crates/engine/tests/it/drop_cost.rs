use serde_json::{Value, json};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn memory(key: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    status.lines().find(|line| line.starts_with(key)).unwrap().split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024
}

#[test]
#[ignore = "measures"]
fn drop_cost() {
    let size: u32 = std::env::var("SIZE").unwrap().parse().unwrap();
    let way = std::env::var("WAY").unwrap();
    let mut s = Session::new_project("t", primitives::builtin("sphere").unwrap(), "builtin:sphere", None, size).unwrap();
    let mut png = Vec::new();
    image::RgbaImage::from_fn(1024, 1024, |x, y| image::Rgba([x as u8, y as u8, 90, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    s.import_resource_bytes("picture.png", png).unwrap();
    s.update();
    let before = memory("VmRSS");
    let commands: Vec<(&str, Value)> = match way.as_str() {
        "image-new" => vec![("layer.add.image", json!({"name": "picture.png", "channel": "mask", "top": true}))],
        "image-old" => vec![("layer.add.fill", json!({})), ("mask.add.bitmap", json!({"image": "picture.png"}))],
        "smart-new" => vec![("layer.add.smartMask", json!({"name": "grunge", "top": true}))],
        "smart-old" => vec![("layer.add.fill", json!({})), ("mask.smart.apply", json!({"name": "grunge"}))],
        other => panic!("{other}"),
    };
    let start = std::time::Instant::now();
    for (command, params) in &commands {
        execute(&mut s, command, params).unwrap();
    }
    let command = start.elapsed();
    s.update();
    println!("COST {size} {way}: commands {:.2} ms, with composite {:.0} ms, RSS before {before} MB, peak {} MB", command.as_secs_f64() * 1e3, start.elapsed().as_secs_f64() * 1e3, memory("VmHWM"));
}
