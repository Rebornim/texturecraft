//! Built-in environments read from their folder, through the real binary: `TEXTURECRAFT_STARTER_ASSETS` names it

use std::path::Path;
use std::process::{Command, Output};

use crate::{project, workdir};

const VARIABLE: &str = "TEXTURECRAFT_STARTER_ASSETS";

fn binary(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_texturecraft-cli"));
    command.env("TEXTURECRAFT_NO_PREFS", "1").env(VARIABLE, folder);
    command
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A starter environment renders from the folder's file silently; without its file it renders and names its stand-in
#[test]
fn render_finds_starter_folder() {
    let dir = workdir("starter");
    let (folder, empty) = (dir.join("hdr"), dir.join("empty"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    let sky = image::Rgb32FImage::from_pixel(16, 8, image::Rgb([2.0, 0.5, 0.25]));
    image::DynamicImage::ImageRgb32F(sky).save_with_format(folder.join("venice_sunset_4k.hdr"), image::ImageFormat::Hdr).unwrap();
    let plain = project(&dir, "plain.tcraft");
    let lit = dir.join("lit.tcraft");

    let set = binary(&folder)
        .args(["run".as_ref(), plain.as_os_str(), "display.set".as_ref(), r#"{"environment":"Venice Sunset"}"#.as_ref(), "-o".as_ref(), lit.as_os_str()])
        .output()
        .unwrap();
    let found = binary(&folder).arg("render").arg(&lit).arg(dir.join("found.png")).args(["--size", "32x32"]).output().unwrap();
    let missing = binary(&empty).arg("render").arg(&lit).arg(dir.join("missing.png")).args(["--size", "32x32"]).output().unwrap();

    assert!(set.status.success(), "{}", stderr(&set));
    assert!(found.status.success(), "{}", stderr(&found));
    assert!(!stderr(&found).contains("warning"), "{}", stderr(&found));
    assert!(missing.status.success(), "{}", stderr(&missing));
    assert!(stderr(&missing).contains("warning: Venice Sunset"), "{}", stderr(&missing));
    std::fs::remove_dir_all(dir).unwrap();
}
