//! `cargo xtask studio-rigs <dir> [rig ...]`: our own studio light rigs as 2048x1024 Radiance `.hdr` maps
//!
//! Each rig is a small scene ray-traced from the ball's position (metres, ball at the origin)
//! - real-size softboxes, strips, octas, a ring light, a window grid, a curved gradient scrim, a fresnel spot or a beauty dish
//! - bounce cards, a dark studio floor the lights actually light, or a fabric light tent lit from outside
//! - a near-black void around them and a faint lens halation, like a photographed studio map
//!
//! The layouts are in `rigs.json` beside this file. Every map is scaled so a white Lambert ball's brightest side gets the
//! rig's `exposure`, so all of them sit at one brightness; the output is the same on every run and machine. The app reads
//! the files from the starter folder like the photographed maps (`texturecraft-core` `starter_environment`)

mod arc_scrim;
mod blackbody;
mod diffuser_texture;
mod emitter;
mod equirect;
mod geometry;
mod hit;
mod lights;
mod panel;
mod panel_shape;
mod sample_set;
mod scene;
mod scrim_band;
mod seeded_random;
mod spec;
mod tent;
mod vec3;

use equirect::Equirect;
use serde_json::{Map, Value};
use spec::Spec;
use vec3::Vec3;

const RIGS_JSON: &str = include_str!("rigs.json");
/// The shipped map size
const MAP_W: usize = 2048;
const MAP_H: usize = 1024;
/// White Lambert peak a rig is scaled to when it sets no `exposure` (about the brightest photographed studio map's)
const DEFAULT_EXPOSURE: f64 = 1.2;
/// Faces are shaped in render units, so the exposure scale is iterated until it moves less than this
const SCALE_SETTLED: f64 = 0.03;
const MAX_PASSES: usize = 4;

pub const USAGE: &str = "studio-rigs <dir> [rig ...]";

/// Writes `<dir>/<rig>_2k.hdr` for the named rigs, or all of them
pub fn run(args: &[&str]) -> Result<(), String> {
    let (dir, names) = args.split_first().ok_or_else(|| format!("usage: cargo xtask {USAGE}"))?;
    let rigs = rigs()?;
    let chosen: Vec<&String> = if names.is_empty() {
        rigs.keys().collect()
    } else {
        names.iter().map(|n| rigs.keys().find(|k| k == n).ok_or(format!("unknown rig `{n}`"))).collect::<Result<_, _>>()?
    };
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    let grid = Equirect::new(MAP_W, MAP_H);
    for name in chosen {
        let spec = rigs.get(name).and_then(Value::as_object).ok_or(format!("rig `{name}` is not an object"))?;
        let (img, k, passes) = generate(&Spec::new(spec), &grid);
        let path = std::path::Path::new(dir).join(format!("{name}_2k.hdr"));
        write_hdr(&path, &img, MAP_W, MAP_H)?;
        let peak = img.iter().flat_map(|p| p.iter()).fold(0.0_f64, |m, v| m.max(*v));
        println!("{name}: peak {peak:.1}, scale {k:.4}, passes {passes}, {}", path.display());
    }
    Ok(())
}

fn rigs() -> Result<Map<String, Value>, String> {
    match serde_json::from_str(RIGS_JSON) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("rigs.json: not an object".into()),
        Err(e) => Err(format!("rigs.json: {e}")),
    }
}

/// The rig's map at `grid`'s size, its exposure scale and the passes it took
fn generate(spec: &Spec, grid: &Equirect) -> (Vec<Vec3>, f64, usize) {
    let target = spec.f("exposure", DEFAULT_EXPOSURE);
    let mut k = spec.f("k_start", 1.0);
    let mut passes = 0;
    loop {
        passes += 1;
        let img = scene::halation(spec, grid, &scene::render(spec, grid, k), k);
        let settled = target / scene::irradiance_peak(grid, &img);
        let img: Vec<Vec3> = img.into_iter().map(|p| p.map(|v| v * settled)).collect();
        if (settled / k - 1.0).abs() < SCALE_SETTLED || passes == MAX_PASSES {
            return (img, settled, passes);
        }
        k = settled;
    }
}

/// `rgb` with even 8-bit RGBE mantissas (the encoder's own rounding): longer runs, files a third smaller, at most 0.8% darker
fn even_mantissa(rgb: [f32; 3]) -> [f32; 3] {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    if max <= 0.0 {
        return rgb;
    }

    let step = 2f32.powi(max.log2().floor() as i32 + 1) / 256.0;
    // the largest channel keeps a mantissa of at least 128, so the shared exponent does not change
    rgb.map(|v| (((v / step).trunc() as u32).min(255) & !1) as f32 * step)
}

fn write_hdr(path: &std::path::Path, img: &[Vec3], w: usize, h: usize) -> Result<(), String> {
    let pixels: Vec<image::Rgb<f32>> = img.iter().map(|p| image::Rgb(even_mantissa(p.map(|v| v.max(0.0) as f32)))).collect();
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    image::codecs::hdr::HdrEncoder::new(std::io::BufWriter::new(file)).encode(&pixels, w, h).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use geometry::{CAMERA_ELEVATION_DEG, around_camera};
    use vec3::{dot, mean};

    /// Small maps keep the tests quick; the shapes only get coarser
    const TEST_W: usize = 256;
    const TEST_H: usize = 128;

    fn each_rig(check: impl Fn(&str, &Spec, &Equirect, &[Vec3])) {
        let rigs = rigs().unwrap();
        let grid = Equirect::new(TEST_W, TEST_H);
        for (name, spec) in &rigs {
            let spec = Spec::new(spec.as_object().unwrap());
            let (img, _, _) = generate(&spec, &grid);
            check(name, &spec, &grid, &img);
        }
    }

    /// Every rig's file lights a white ball to the rig's exposure, so switching rigs keeps the model's brightness
    #[test]
    fn exposure_is_normalised() {
        let dir = std::env::temp_dir().join(format!("studio-rigs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        each_rig(|name, spec, grid, img| {
            let path = dir.join(format!("{name}.hdr"));
            write_hdr(&path, img, grid.w, grid.h).unwrap();
            let read: Vec<Vec3> = image::open(&path).unwrap().into_rgb32f().pixels().map(|p| p.0.map(f64::from)).collect();
            let peak = scene::irradiance_peak(grid, &read);
            let target = spec.f("exposure", DEFAULT_EXPOSURE);
            assert!((peak / target - 1.0).abs() < 0.02, "{name}: peak {peak} for {target}");
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Straight behind the ball, as the default camera sees it, the void stays dark: the model stands out from the backdrop
    #[test]
    fn backdrop_behind_the_ball_stays_dark() {
        each_rig(|name, spec, grid, img| {
            if spec.has("tent") {
                return;
            }
            let behind = around_camera(180.0, -CAMERA_ELEVATION_DEG);
            let brightest = img.iter().map(|p| mean(*p)).fold(0.0, f64::max);
            let cone = (0..img.len()).filter(|&i| dot(grid.dirs[i], behind) > 25f64.to_radians().cos() && grid.dirs[i][1] > -0.2);
            let backdrop = cone.map(|i| mean(img[i])).fold(0.0, f64::max);
            assert!(backdrop < 0.05 * brightest, "{name}: backdrop {backdrop} of {brightest}");
        });
    }
}
