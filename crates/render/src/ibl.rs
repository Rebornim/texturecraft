//! Image-based lighting, computed on the CPU: procedural HDR environments (no image assets),
//! a GGX-prefiltered mip chain for specular, and 9 spherical-harmonics coefficients for
//! diffuse.
//!
//! Equirect convention: `u = φ / 2π`, `v = θ / π`, direction
//! `(sin θ cos φ, cos θ, sin θ sin φ)`; row 0 is straight up.

use std::f32::consts::{PI, TAU};

use rayon::prelude::*;
use texturecraft_compose::ImageRes;
use texturecraft_compose::environment_key_light::EnvironmentKeyLight;
use texturecraft_compose::environment_sky;
use texturecraft_core::starter_environment::StarterEnvironment;
use texturecraft_core::starter_key_light::StarterKeyLight;
use texturecraft_geom::glam::{Vec2, Vec3};

/// An equirect HDR image (linear RGB).
#[derive(Clone, Debug)]
pub struct EnvImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<[f32; 3]>,
}

pub use texturecraft_compose::environment_sky::{dir_of, radiance, sh_basis, uv_of};
pub use texturecraft_core::project::ENVIRONMENTS;

/// Render a built-in environment (unknown names give the default studio).
pub fn environment(name: &str, width: u32) -> EnvImage {
    let w = width.clamp(16, 4096);
    let h = w / 2;
    let mut data = vec![[0.0f32; 3]; (w * h) as usize];
    data.par_chunks_mut(w as usize).enumerate().for_each(|(y, row)| {
        for (x, px) in row.iter_mut().enumerate() {
            let d = dir_of((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            *px = radiance(name, d).to_array();
        }
    });
    EnvImage { width: w, height: h, data }
}

impl EnvImage {
    fn get(&self, x: i64, y: i64) -> Vec3 {
        let xx = x.rem_euclid(self.width as i64) as u32;
        let yy = y.clamp(0, self.height as i64 - 1) as u32;
        self.data.get((yy * self.width + xx) as usize).map(|v| Vec3::from(*v)).unwrap_or(Vec3::ZERO)
    }

    /// Bilinear lookup by direction.
    pub fn sample(&self, d: Vec3) -> Vec3 {
        let uv = uv_of(d);
        let (fx, fy) = (uv.x * self.width as f32 - 0.5, uv.y * self.height as f32 - 0.5);
        let (x0, y0) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let a = self.get(x0, y0).lerp(self.get(x0 + 1, y0), tx);
        let b = self.get(x0, y0 + 1).lerp(self.get(x0 + 1, y0 + 1), tx);
        a.lerp(b, ty)
    }

    /// Box-downsample by 2.
    pub fn half(&self) -> EnvImage {
        Self::half_from(self.width, self.height, |x, y| self.get(i64::from(x), i64::from(y)))
    }

    fn half_from(width: u32, height: u32, texel: impl Fn(u32, u32) -> Vec3 + Sync) -> Self {
        let (width, height, data) = environment_sky::half(width, height, texel);
        Self { width, height, data: data.into_iter().map(|rgb| rgb.to_array()).collect() }
    }

    /// An imported equirect image (`rgba` row-major, top row first, sRGB-encoded when `srgb`) as
    /// linear radiance: non-finite and negative values become 0, values are capped to the f16
    /// range, and images larger than [`MAX_IMPORT_WIDTH`] are box-downsampled. None when the
    /// pixel count does not match the size.
    pub fn from_rgba(width: u32, height: u32, rgba: &[[f32; 4]], srgb: bool) -> Option<EnvImage> {
        Self::from_pixels(width, height, rgba, srgb)
    }

    /// An equirectangular linear RGB image with the same radiance and size limits as an RGBA import.
    pub fn from_linear_rgb(width: u32, height: u32, rgb: &[[f32; 3]]) -> Option<EnvImage> {
        Self::from_pixels(width, height, rgb, false)
    }

    fn from_pixels<const COMPONENTS: usize>(width: u32, height: u32, pixels: &[[f32; COMPONENTS]], srgb: bool) -> Option<EnvImage> {
        if width == 0 || height == 0 || pixels.len() as u64 != u64::from(width) * u64::from(height) {
            return None;
        }

        let linear_rgb = |pixel: &[f32; COMPONENTS]| std::array::from_fn(|component| environment_sky::environment_linear(pixel[component], srgb));
        let mut img = if width > MAX_IMPORT_WIDTH || height > MAX_IMPORT_WIDTH {
            // Linearize only the texels that contribute to the first reduced level
            Self::half_from(width, height, |x, y| Vec3::from(linear_rgb(&pixels[y as usize * width as usize + x as usize])))
        } else {
            Self { width, height, data: pixels.par_iter().map(linear_rgb).collect() }
        };

        while img.width > MAX_IMPORT_WIDTH || img.height > MAX_IMPORT_WIDTH {
            img = img.half();
        }

        // The mip chain needs at least 4×2 texels at its last level
        if img.width < 128 || img.height < 64 {
            let (w, h) = (img.width.max(128), img.height.max(64));
            let data = (0..w * h).map(|i| img.sample(dir_of(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32)).to_array()).collect();
            img = EnvImage { width: w, height: h, data };
        }
        Some(img)
    }
}

/// Widest imported environment kept (2K equirect: about 5.6 texels per degree).
pub const MAX_IMPORT_WIDTH: u32 = 2048;

fn hammersley(i: u32, n: u32) -> Vec2 {
    Vec2::new(i as f32 / n as f32, i.reverse_bits() as f32 * 2.328_306_4e-10)
}

/// How roughness picks a level: `Linear` (`rough * (levels-1)`, drawn environments) or `Perceptual` (`sqrt(rough) * (levels-1)`, images)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LodCurve {
    Linear,
    Perceptual,
}

/// The level (fractional, for a trilinear lookup) that holds roughness `rough`
pub fn roughness_to_lod(rough: f32, curve: LodCurve, levels: u32) -> f32 {
    let last = levels.saturating_sub(1) as f32;
    let rough = rough.clamp(0.0, 1.0);
    match curve {
        LodCurve::Linear => rough * last,
        LodCurve::Perceptual => rough.sqrt() * last,
    }
}

/// The roughness level `level` of `levels` is filtered for (the inverse of [`roughness_to_lod`])
fn level_roughness(level: u32, curve: LodCurve, levels: u32) -> f32 {
    let t = level as f32 / levels.saturating_sub(1).max(1) as f32;
    match curve {
        LodCurve::Linear => t,
        LodCurve::Perceptual => t * t,
    }
}

/// The value the shaders read as the environment's lod scale (`Globals.env.y`): the last level, negative for the perceptual curve
pub fn lod_scale(curve: LodCurve, levels: u32) -> f32 {
    let last = levels.saturating_sub(1) as f32;
    match curve {
        LodCurve::Linear => last,
        LodCurve::Perceptual => -last,
    }
}

/// Levels of the built-in environments' chain
pub const LEGACY_LEVELS: u32 = 6;

/// Levels for an image `height` texels tall: one per halving, 6 to 8 (imports are at least 64 tall, so small ones keep 6)
pub fn image_levels(height: u32) -> u32 {
    height.max(1).ilog2().clamp(LEGACY_LEVELS, 8)
}

/// A prefiltered environment: the mip chain the shaders sample, the curve that indexes it, its diffuse light and its key light
#[derive(Clone, Debug)]
pub struct Prefiltered {
    pub levels: Vec<EnvImage>,
    pub curve: LodCurve,
    /// Diffuse irradiance ([`sh9`]) of what the levels hold, without an extracted key light
    pub sh: [[f32; 3]; 9],
    pub light: EnvLight,
}

/// Where an environment's key light (the one that casts shadows) comes from
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnvLight {
    /// The display's fixed light, as before environment images
    Fixed,
    /// Pulled out of the image: always on, since the image no longer holds its energy
    Extracted(EnvironmentKeyLight),
    /// The display's light turned toward `dir` (environment space), its strength times `scale`
    Toward { dir: [f32; 3], scale: f32 },
}

/// The key light colour and spread when the light is not an extracted one (white, spread 0: the shaders leave it as it is)
pub const PLAIN_KEY_LIGHT: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

/// An image lights from its brightest side only when the side stands out by this much (first SH band over the constant one)
const MIN_SIDEDNESS: f32 = 0.1;

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

impl EnvLight {
    /// `Globals.light` (before the environment's turn) and `Globals.key_light` from the display's `light` (environment space, w 0 = off)
    pub fn key_light(&self, light: [f32; 4]) -> ([f32; 4], [f32; 4]) {
        match *self {
            EnvLight::Extracted(k) => {
                let strength = luminance(k.irradiance).max(1e-6);
                let [r, g, b] = k.irradiance.map(|v| v / strength);
                ([k.dir[0], k.dir[1], k.dir[2], strength], [r, g, b, k.spread])
            }
            _ if light[3] <= 0.0 => (light, PLAIN_KEY_LIGHT),
            EnvLight::Toward { dir: [x, y, z], scale } => ([x, y, z, light[3] * scale], PLAIN_KEY_LIGHT),
            EnvLight::Fixed => (light, PLAIN_KEY_LIGHT),
        }
    }

    /// Toward the brightest side of the diffuse light `sh`, or the fixed light when no side stands out
    fn brightest_side(sh: &[[f32; 3]; 9]) -> EnvLight {
        let band = Vec3::new(luminance(sh[3]), luminance(sh[1]), luminance(sh[2]));
        if band.length() < MIN_SIDEDNESS * luminance(sh[0]) {
            return EnvLight::Fixed;
        }

        EnvLight::Toward { dir: band.normalize().to_array(), scale: 1.0 }
    }
}

/// The unit direction `elevation_deg` above the horizon at `azimuth_deg` (the equirect's u times 360)
pub fn direction_of(elevation_deg: f32, azimuth_deg: f32) -> Vec3 {
    dir_of(azimuth_deg / 360.0, 0.5 - elevation_deg / 180.0)
}

impl Prefiltered {
    /// A built-in environment's chain (the filter every project had before environment images)
    pub fn built_in(env: &EnvImage) -> Prefiltered {
        Prefiltered { levels: prefilter(env, LEGACY_LEVELS), curve: LodCurve::Linear, sh: sh9(env), light: EnvLight::Fixed }
    }

    /// An image's chain: unclamped, more levels on the perceptual curve; the browser keeps the drawn filter (too slow without threads)
    pub fn image(env: &EnvImage) -> Prefiltered {
        if cfg!(target_arch = "wasm32") {
            return Self::built_in(env);
        }

        let sh = sh9(env);
        Prefiltered { levels: prefilter_image(env, image_levels(env.height)), curve: LodCurve::Perceptual, sh, light: EnvLight::brightest_side(&sh) }
    }

    /// An image's chain and key light found as `key` says; an extracted light leaves the rough levels and SH, level 0 keeps it for mirrors
    pub fn lit_image(env: &EnvImage, key: StarterKeyLight) -> Prefiltered {
        if cfg!(target_arch = "wasm32") {
            return Self::built_in(env);
        }

        match key {
            StarterKeyLight::Toward { elevation_deg, azimuth_deg, scale } => {
                Prefiltered { light: EnvLight::Toward { dir: direction_of(elevation_deg, azimuth_deg).to_array(), scale }, ..Self::image(env) }
            }
            StarterKeyLight::FromImage => match EnvironmentKeyLight::extract(env.width, env.height, &env.data) {
                Some((rest, light)) => {
                    let rest = EnvImage { data: rest, ..env.clone() };
                    let levels = prefilter_image_from(env, &rest, image_levels(env.height));
                    Prefiltered { levels, curve: LodCurve::Perceptual, sh: sh9(&rest), light: EnvLight::Extracted(light) }
                }
                None => Self::image(env),
            },
        }
    }

    /// The value for `Globals.env.y` (see [`lod_scale`])
    pub fn lod_scale(&self) -> f32 {
        lod_scale(self.curve, self.levels.len() as u32)
    }

    /// The level for roughness `rough` (see [`roughness_to_lod`])
    pub fn lod(&self, rough: f32) -> f32 {
        roughness_to_lod(rough, self.curve, self.levels.len() as u32)
    }
}

/// An environment ready to upload: what [`Prefiltered`] holds, with each level packed as the GPU texture's f16 RGBA texels
#[derive(Clone, Debug)]
pub struct PreparedEnvironment {
    /// The environment's name (a starter or built-in one, or `resource:<name>`)
    pub name: String,
    /// Whether the levels come from an image rather than a built-in environment drawn in code
    pub is_image: bool,
    /// Each level's width, height and texels, finest first
    pub levels: Vec<(u32, u32, Vec<u8>)>,
    pub curve: LodCurve,
    pub sh: [[f32; 3]; 9],
    pub light: EnvLight,
}

impl PreparedEnvironment {
    /// Filters environment `name`: `image` when it holds a usable one (an import or a starter file), else the built-in of that name
    pub fn new(name: &str, image: Option<&ImageRes>) -> PreparedEnvironment {
        let imported = image.and_then(|image| EnvImage::from_rgba(image.width, image.height, &image.rgba, image.srgb));
        let filtered = match &imported {
            Some(env) => Prefiltered::lit_image(env, StarterEnvironment::find(name).map_or(StarterKeyLight::FromImage, |entry| entry.key_light)),
            None => Prefiltered::built_in(&environment(name, environment_sky::VIEWPORT_WIDTH)),
        };
        let pack = |level: &EnvImage| -> Vec<u8> {
            level.data.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).flat_map(|v| half::f16::from_f32(v).to_le_bytes()).collect()
        };
        PreparedEnvironment {
            name: name.to_owned(),
            is_image: imported.is_some(),
            levels: filtered.levels.iter().map(|level| (level.width, level.height, pack(level))).collect(),
            curve: filtered.curve,
            sh: filtered.sh,
            light: filtered.light,
        }
    }
}

/// The source pyramid of filtered importance sampling: `env`, then box halvings down to 8 wide
fn pyramid(env: EnvImage) -> Vec<EnvImage> {
    let mut pyramid = vec![env];
    while pyramid.len() < 10 && pyramid.last().is_some_and(|p| p.width > 8) {
        if let Some(next) = pyramid.last().map(EnvImage::half) {
            pyramid.push(next);
        }
    }
    pyramid
}

/// One level `size` big for GGX `alpha`: each sample reads the pyramid level covering its lobe share, at least `min_lod` (no aliasing)
fn filter_level(source: &EnvImage, pyramid: &[EnvImage], size: (u32, u32), alpha: f32, samples: u32, trilinear: bool, min_lod: f32) -> EnvImage {
    let a = alpha.max(1e-3);
    let (w, h) = size;
    let sa_texel = 4.0 * PI / (source.width as f32 * source.height as f32);
    let top_lod = pyramid.len().saturating_sub(1) as f32;
    // With n = v, each sample's half vector, n·l and pyramid level depend only on its index: tabulate them once per level
    let table: Vec<(Vec3, f32, f32)> = (0..samples)
        .filter_map(|i| {
            let xi = hammersley(i, samples);
            let phi = TAU * xi.x;
            let cos_t = ((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y)).max(0.0).sqrt();
            let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
            let ndl = 2.0 * cos_t * cos_t - 1.0;
            if ndl <= 0.0 {
                return None;
            }

            let dd = a * a / (PI * ((cos_t * cos_t) * (a * a - 1.0) + 1.0).powi(2)).max(1e-8);
            let sa_sample = 1.0 / (samples as f32 * dd / 4.0 + 1e-6);
            let lod = (0.5 * (sa_sample / sa_texel).log2() + 1.0).max(min_lod).clamp(0.0, top_lod);
            Some((Vec3::new(sin_t * phi.cos(), sin_t * phi.sin(), cos_t), ndl, if trilinear { lod } else { lod.round() }))
        })
        .collect();
    let wsum: f32 = table.iter().map(|t| t.1).sum();
    let fetch = |d: Vec3, lod: f32| -> Vec3 {
        let finer = lod.floor() as usize;
        let blend = lod - finer as f32;
        let from_finer = pyramid.get(finer).map_or(Vec3::ZERO, |p| p.sample(d));
        match pyramid.get(finer + 1) {
            Some(coarser) if blend > 1e-3 => from_finer.lerp(coarser.sample(d), blend),
            _ => from_finer,
        }
    };
    let mut data = vec![[0.0f32; 3]; (w * h) as usize];
    data.par_chunks_mut(w as usize).enumerate().for_each(|(y, row)| {
        for (x, px) in row.iter_mut().enumerate() {
            let n = dir_of((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let up = if n.y.abs() < 0.999 { Vec3::Y } else { Vec3::X };
            let tx = up.cross(n).normalize();
            let ty = n.cross(tx);
            let mut acc = Vec3::ZERO;
            for (hv, ndl, lod) in &table {
                let hw = tx * hv.x + ty * hv.y + n * hv.z;
                acc += fetch(hw * (2.0 * hv.z) - n, *lod) * *ndl;
            }
            *px = (acc / wsum.max(1e-6)).to_array();
        }
    });
    EnvImage { width: w, height: h, data }
}

/// GGX samples per texel of a level: every level of the drawn environments' chain and an image's first rough level
const LEVEL_SAMPLES: u32 = 128;
/// From this level of an image's chain on, a lobe spans enough of a hot sun that it needs trilinear reads and more samples
const FIRST_SMOOTHED_LEVEL: u32 = 2;
/// GGX samples per texel of an image's levels from [`FIRST_SMOOTHED_LEVEL`] on
const SMOOTHED_LEVEL_SAMPLES: u32 = 512;

/// The image filter, level `l` for roughness `(l / (levels-1))²`: unclamped, with smoothed rough levels (no sun streaks)
pub fn prefilter_image(env: &EnvImage, levels: u32) -> Vec<EnvImage> {
    prefilter_image_from(env, env, levels)
}

/// [`prefilter_image`] with level 0 `top` and the rough levels filtered from `env` (`top` without its extracted light; same size)
pub fn prefilter_image_from(top: &EnvImage, env: &EnvImage, levels: u32) -> Vec<EnvImage> {
    let levels = levels.clamp(1, 8);
    let pyramid = pyramid(env.clone());
    let mut out = vec![top.clone()];
    let mut size = (env.width, env.height);
    for l in 1..levels {
        size = ((size.0 / 2).max(4), (size.1 / 2).max(2));
        let rough = level_roughness(l, LodCurve::Perceptual, levels);
        let smoothed = l >= FIRST_SMOOTHED_LEVEL;
        let samples = if smoothed { SMOOTHED_LEVEL_SAMPLES } else { LEVEL_SAMPLES };
        out.push(filter_level(env, &pyramid, size, rough * rough, samples, smoothed, l as f32));
    }
    out
}

/// The drawn environments' chain: level `l` for roughness `l / (levels-1)`, from a source clamped to 64 (their filter before images)
pub fn prefilter(env: &EnvImage, levels: u32) -> Vec<EnvImage> {
    let levels = levels.clamp(1, 8);
    // Clamp fireflies, then build a box pyramid to sample from (filtered importance sampling)
    let clamped = EnvImage { data: env.data.iter().map(|c| c.map(|v| v.min(64.0))).collect(), ..env.clone() };
    let pyramid = pyramid(clamped);
    let mut out = vec![env.clone()];
    let mut size = (env.width, env.height);
    for l in 1..levels {
        size = ((size.0 / 2).max(4), (size.1 / 2).max(2));
        let rough = level_roughness(l, LodCurve::Linear, levels);
        out.push(filter_level(env, &pyramid, size, rough * rough, LEVEL_SAMPLES, false, 0.0));
    }
    out
}

/// Diffuse irradiance as 9 SH coefficients, convolved with the cosine lobe and divided by π, so `Σ c·Y(n)` times albedo is the diffuse radiance
pub fn sh9(env: &EnvImage) -> [[f32; 3]; 9] {
    environment_sky::sh9_averaged(env.width, env.height, |x, y| env.get(x as i64, y as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uv_and_direction_round_trip() {
        for i in 1..20 {
            for j in 1..10 {
                let (u, v) = (i as f32 / 20.0, j as f32 / 10.0);
                let back = uv_of(dir_of(u, v));
                assert!((back.x - u).abs() < 1e-4 && (back.y - v).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn sh_of_a_uniform_environment_is_constant_irradiance() {
        let env = EnvImage { width: 64, height: 32, data: vec![[1.0, 1.0, 1.0]; 64 * 32] };
        let c = sh9(&env);
        for d in [Vec3::Y, Vec3::X, Vec3::NEG_Z, Vec3::new(0.3, -0.8, 0.5).normalize()] {
            let b = sh_basis(d);
            let e: f32 = (0..9).map(|k| c[k][0] * b[k]).sum();
            assert!((e - 1.0).abs() < 0.03, "{e}");
        }
    }

    #[test]
    fn prefilter_levels_shrink_and_stay_finite() {
        let env = environment("Studio Soft", 128);
        let mips = prefilter(&env, 5);
        assert_eq!(mips.len(), 5);
        assert!(mips[4].width < mips[1].width);
        for m in &mips {
            assert!(m.data.iter().all(|c| c.iter().all(|v| v.is_finite() && *v >= 0.0)));
        }
        for name in ENVIRONMENTS {
            let e = environment(name, 64);
            assert!(e.data.iter().any(|c| c[0] > 0.5), "{name} has no light");
        }
    }

    #[test]
    fn imported_images_become_safe_linear_environments() {
        assert!(EnvImage::from_rgba(4, 2, &[[0.0; 4]; 7], false).is_none(), "pixel count must match");
        // HDR values stay above 1; NaN, infinity and negatives become 0; tiny images grow to 128×64.
        let px = [[50.0, f32::NAN, -1.0, 1.0], [f32::INFINITY, 0.5, 0.25, 1.0]];
        let e = EnvImage::from_rgba(2, 1, &px, false).unwrap();
        assert_eq!((e.width, e.height), (128, 64));
        assert!(e.data.iter().all(|c| c.iter().all(|v| v.is_finite() && *v >= 0.0)));
        assert!(e.data.iter().any(|c| c[0] > 40.0), "HDR range is kept");
        // 8-bit images are sRGB-decoded; big ones are halved down to the import limit.
        let e = EnvImage::from_rgba(4096, 2048, &vec![[0.5, 0.5, 0.5, 1.0]; 4096 * 2048], true).unwrap();
        assert_eq!((e.width, e.height), (MAX_IMPORT_WIDTH, MAX_IMPORT_WIDTH / 2));
        assert!((e.data[0][0] - 0.214).abs() < 0.01, "{}", e.data[0][0]);
        let mips = prefilter(&e, 6);
        assert!(mips.iter().all(|m| m.data.iter().all(|c| c.iter().all(|v| v.is_finite()))));
    }

    fn flat(width: u32, height: u32, value: f32) -> EnvImage {
        EnvImage { width, height, data: vec![[value; 3]; (width * height) as usize] }
    }

    fn set(env: &mut EnvImage, x: u32, y: u32, value: f32) {
        env.data[(y * env.width + x) as usize] = [value; 3];
    }

    fn total(img: &EnvImage) -> f64 {
        img.data.iter().map(|c| f64::from(c[0])).sum()
    }

    /// The level of a prefiltered chain at roughness `rough`, read the way the shaders read it (trilinear)
    fn shade(p: &Prefiltered, d: Vec3, rough: f32) -> f32 {
        let lod = p.lod(rough);
        let l0 = lod.floor() as usize;
        let a = p.levels[l0].sample(d).x;
        p.levels.get(l0 + 1).map_or(a, |next| a + (next.sample(d).x - a) * (lod - l0 as f32))
    }

    /// Largest difference from a converged (4096-sample) filter of the same level, over that level's peak
    fn error_vs_converged(level: &EnvImage, source: &EnvImage, alpha: f32, min_lod: f32) -> f32 {
        let reference = filter_level(source, &pyramid(source.clone()), (level.width, level.height), alpha, 4096, true, min_lod);
        let peak = reference.data.iter().map(|c| c[0]).fold(0.0, f32::max);
        level.data.iter().zip(&reference.data).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max) / peak.max(1e-6)
    }

    #[test]
    fn prefilter_keeps_hot_source_energy() {
        // The filter is linear: a 10 000-nit spot gives 200 times what a 50-nit one gives to every rough level
        let base = flat(256, 128, 0.0);
        let with_spot = |value: f32| {
            let mut env = base.clone();
            for (x, y) in [(64, 40), (65, 40), (64, 41), (65, 41)] {
                set(&mut env, x, y, value);
            }
            Prefiltered::image(&env)
        };
        let (dim, hot) = (with_spot(50.0), with_spot(10_000.0));
        for l in 1..dim.levels.len() {
            let ratio = total(&hot.levels[l]) / total(&dim.levels[l]);
            assert!((ratio / 200.0 - 1.0).abs() < 0.01, "level {l}: the hot spot adds {ratio:.1}x the dim one's light, not 200x");
        }
    }

    #[test]
    fn rough_reflection_has_no_ghost() {
        // A 1-texel bright line seen at roughness 0.1: one soft line, not a sharp line over a blurred copy
        let mut env = flat(512, 256, 0.1);
        for y in 0..256 {
            set(&mut env, 256, y, 10.0);
        }
        let p = Prefiltered::image(&env);
        let profile: Vec<f32> = (-12..=12).map(|k| shade(&p, dir_of((256.5 + k as f32) / 512.0, 0.5), 0.1) - 0.1).collect();
        let peak = profile.iter().enumerate().fold((0, 0.0f32), |best, (i, v)| if *v > best.1 { (i, *v) } else { best }).0;
        assert!((4..profile.len() - 4).contains(&peak), "{profile:?}");
        let shoulder = (profile[peak - 2] + profile[peak + 2]) / 2.0;
        assert!(profile[peak] < 4.0 * shoulder, "sharp spike over a blurred copy: {profile:?}");
        let falls = |a: f32, b: f32| b <= a + 1e-4 * profile[peak];
        assert!(profile[..=peak].windows(2).all(|w| falls(w[1], w[0])) && profile[peak..].windows(2).all(|w| falls(w[0], w[1])), "not one lobe: {profile:?}");
    }

    #[test]
    fn rough_level_is_smooth_around_a_sun() {
        // Guard: unclamped light needs trilinear reads and more samples or a sun streaks; the cheap filter must fail this bound
        let mut env = flat(1024, 512, 0.5);
        for (x, y) in [(300, 170), (301, 170), (300, 171), (301, 171)] {
            set(&mut env, x, y, 20_000.0);
        }
        let levels = image_levels(env.height);
        let filtered = prefilter_image(&env, levels);
        let cheap_pyramid = pyramid(env.clone());
        for l in 3..6 {
            let alpha = level_roughness(l, LodCurve::Perceptual, levels).powi(2);
            let level = &filtered[l as usize];
            let error = error_vs_converged(level, &env, alpha, l as f32);
            let cheap = filter_level(&env, &cheap_pyramid, (level.width, level.height), alpha, 128, false, l as f32);
            let cheap = error_vs_converged(&cheap, &env, alpha, l as f32);
            eprintln!("level {l}: error {error:.4}, cheap filter {cheap:.4}");
            assert!(error < 0.05, "level {l} is blotchy around the sun: {error}");
            assert!(cheap > 0.05, "level {l}: the guard no longer tells the cheap filter apart ({cheap})");
        }
    }

    #[test]
    fn unclamped_filter_has_no_sparkles() {
        // Guard: scattered 1-texel hot spots (fireflies) blur into the low rough levels instead of sparkling there
        let mut env = flat(512, 256, 1.0);
        for i in 0..200u32 {
            set(&mut env, (i * 137 + 11) % 512, 20 + (i * 59) % 216, 2_000.0);
        }
        let levels = image_levels(env.height);
        let filtered = prefilter_image(&env, levels);
        for l in 2..4 {
            let alpha = level_roughness(l, LodCurve::Perceptual, levels).powi(2);
            let error = error_vs_converged(&filtered[l as usize], &env, alpha, l as f32);
            eprintln!("level {l}: error {error:.4}");
            assert!(error < 0.05, "level {l} sparkles: {error}");
        }
    }

    #[test]
    fn level_count_follows_image_height() {
        // Small imports keep the built-in count; a 2K map (1024 tall) gets 8 levels, so low roughness has its own
        assert_eq!(Prefiltered::image(&flat(128, 64, 1.0)).levels.len() as u32, LEGACY_LEVELS);
        let big = Prefiltered::image(&flat(512, 256, 1.0));
        assert_eq!(big.levels.len(), 8);
        assert_eq!(big.curve, LodCurve::Perceptual);
        assert!(big.levels.last().is_some_and(|l| l.height >= 2));
        assert_eq!(image_levels(1024), 8);
    }

    /// What the viewport uploads holds every texel of every level, level 0 being the image itself
    #[test]
    fn prepared_environment_packs_every_level() {
        let sky = ImageRes::new(128, 64, vec![[0.25, 0.5, 2.0, 1.0]; 128 * 64], false);
        let prepared = PreparedEnvironment::new("resource:sky", Some(&sky));
        let drawn = PreparedEnvironment::new("Studio Soft", None);

        assert!(prepared.is_image && !drawn.is_image);
        for (width, height, bytes) in prepared.levels.iter().chain(&drawn.levels) {
            assert_eq!(bytes.len() as u32, width * height * 8);
        }
        let first: Vec<f32> = prepared.levels[0].2[..8].chunks(2).map(|v| half::f16::from_le_bytes([v[0], v[1]]).to_f32()).collect();
        assert_eq!(first, [0.25, 0.5, 2.0, 1.0]);
    }

    /// The display's light with shadows on (direction in environment space, strength)
    const SHADOWS_ON: [f32; 4] = [0.5, 0.8, 0.4, 2.5];

    /// A dim sky with a hot 2x2 sun toward `dir`
    fn sunny(dir: Vec3) -> EnvImage {
        let mut env = flat(512, 256, 0.3);
        let uv = uv_of(dir.normalize());
        let (x, y) = ((uv.x * 512.0) as u32, (uv.y * 256.0) as u32);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            set(&mut env, x + dx, y + dy, 30_000.0);
        }
        env
    }

    /// Diffuse irradiance toward `n` from SH coefficients (red channel)
    fn irradiance(sh: &[[f32; 3]; 9], n: Vec3) -> f32 {
        sh_basis(n).iter().zip(sh).map(|(b, c)| b * c[0]).sum()
    }

    #[test]
    fn key_light_follows_image_sun() {
        let toward = Vec3::new(-0.4, 0.5, 0.75).normalize();
        let env = sunny(toward);
        let lit = Prefiltered::lit_image(&env, StarterKeyLight::FromImage);
        let (light, colour) = lit.light.key_light(SHADOWS_ON);
        assert!(Vec3::new(light[0], light[1], light[2]).dot(toward) > 0.99, "shadows fall away from the sun, not from {light:?}");
        assert!(colour[3] > 0.0, "the shaders see an extracted light");
        assert_eq!(lit.light.key_light([0.0; 4]), (light, colour), "the sun keeps lighting with shadows off");

        // The sun's energy moves into the key light, out of the diffuse light and the rough levels; level 0 keeps it for mirrors
        let plain = Prefiltered::image(&env);
        let (before, after) = (irradiance(&plain.sh, toward), irradiance(&lit.sh, toward) + light[3] / PI);
        assert!((after / before - 1.0).abs() < 0.1, "diffuse light toward the sun {before} became {after}");
        assert!(total(&lit.levels[3]) < 0.5 * total(&plain.levels[3]), "the sun still blurs into the rough levels");
        assert_eq!(total(&lit.levels[0]), total(&plain.levels[0]));
    }

    #[test]
    fn key_light_without_sun_uses_dominant_direction() {
        // An overcast sky brighter on the +x side: shadows fall away from that side, at the display's strength
        let mut env = flat(256, 128, 0.5);
        for (i, texel) in env.data.iter_mut().enumerate() {
            let d = dir_of(((i % 256) as f32 + 0.5) / 256.0, ((i / 256) as f32 + 0.5) / 128.0);
            *texel = [0.5 + 2.0 * d.x.max(0.0); 3];
        }
        let lit = Prefiltered::lit_image(&env, StarterKeyLight::FromImage);
        let (light, colour) = lit.light.key_light(SHADOWS_ON);
        assert!(light[0] > 0.9 * Vec3::new(light[0], light[1], light[2]).length(), "{light:?}");
        assert_eq!((light[3], colour), (SHADOWS_ON[3], PLAIN_KEY_LIGHT));
        assert_eq!(lit.light.key_light([0.0; 4]).0[3], 0.0, "shadows off turns it off, as before");

        // An even sky has no side: the fixed light stays
        assert_eq!(Prefiltered::lit_image(&flat(256, 128, 2.0), StarterKeyLight::FromImage).light, EnvLight::Fixed);
    }

    #[test]
    fn key_light_override_replaces_extracted() {
        let env = sunny(Vec3::new(0.0, 0.2, 1.0));
        let key = StarterKeyLight::Toward { elevation_deg: 90.0, azimuth_deg: 0.0, scale: 0.5 };
        let lit = Prefiltered::lit_image(&env, key);
        let (light, colour) = lit.light.key_light(SHADOWS_ON);
        assert!(light[1] > 0.999, "straight down: {light:?}");
        assert!(light[3] < SHADOWS_ON[3] && colour == PLAIN_KEY_LIGHT);
        assert_eq!(total(&lit.levels[3]), total(&Prefiltered::image(&env).levels[3]), "the image keeps its sun");
    }

    #[test]
    fn key_light_unchanged_for_synthetic() {
        // Guard: drawn environments keep the fixed light, on and off, so old projects render as before
        for name in ENVIRONMENTS {
            let p = Prefiltered::built_in(&environment(name, 64));
            assert_eq!(p.light, EnvLight::Fixed, "{name}");
            for light in [SHADOWS_ON, [0.0; 4]] {
                assert_eq!(p.light.key_light(light), (light, PLAIN_KEY_LIGHT), "{name}");
            }
        }
    }

    /// CPU cost of a 2K import: `cargo test -p texturecraft-render --release -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn bench_prefilter_2k() {
        let src = environment("Sunset", 2048);
        let t = std::time::Instant::now();
        let mips = prefilter(&src, 6);
        let sh = sh9(&src);
        println!("2K environment: prefilter + SH {:.0} ms ({} levels, sh0 {:?})", t.elapsed().as_secs_f64() * 1000.0, mips.len(), sh[0]);
    }
}
