//! Reading the built-in environments that ship as image files in the install's starter folder

use std::path::{Path, PathBuf};
use std::sync::Arc;

use texturecraft_compose::ImageRes;
use texturecraft_compose::starter_registry::StarterRegistry;
use texturecraft_core::starter_environment::StarterEnvironment;

use crate::Session;

/// Environment variable naming the starter folder of a development checkout
pub const STARTER_ASSETS_VARIABLE: &str = "TEXTURECRAFT_STARTER_ASSETS";

/// The starter folder's name beside the executable
const STARTER_ASSETS_DIR: &str = "starter_assets";

/// The directory in the starter folder that holds environment images
const ENVIRONMENTS_DIR: &str = "environments";

/// Largest starter environment read: a 4K equirect image
const MAX_TEXELS: u64 = 4096 * 2048;

/// Largest file read: an uncompressed Radiance image at the texel limit (4 bytes a texel) plus room for its header
const MAX_FILE_BYTES: u64 = MAX_TEXELS * 4 + (1 << 16);

/// The starter folder: the development path in [`STARTER_ASSETS_VARIABLE`], else `starter_assets` beside the executable
pub fn starter_assets_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(STARTER_ASSETS_VARIABLE).filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }

    let executable = std::env::current_exe().ok()?;
    Some(executable.parent()?.join(STARTER_ASSETS_DIR))
}

/// Where starter folder `dir` keeps the image of `entry`
pub fn environment_path(dir: &Path, entry: &StarterEnvironment) -> PathBuf {
    dir.join(ENVIRONMENTS_DIR).join(entry.file_name)
}

/// The image of `entry` read from starter folder `dir`: linear radiance with the entry's exposure applied, unusable values as 0
pub fn load(dir: &Path, entry: &StarterEnvironment) -> Result<Arc<ImageRes>, String> {
    let path = environment_path(dir, entry);
    let failed = |reason: String| format!("{}: {reason}", path.display());
    let size = std::fs::metadata(&path).map_err(|error| failed(error.to_string()))?.len();
    if size > MAX_FILE_BYTES {
        return Err(failed(format!("{size} bytes, more than {MAX_FILE_BYTES}")));
    }

    let bytes = std::fs::read(&path).map_err(|error| failed(error.to_string()))?;
    let decoded = texturecraft_formats::decode_image_within(&bytes, MAX_TEXELS).map_err(|error| failed(error.to_string()))?;
    if decoded.srgb {
        return Err(failed("not a high dynamic range image".into()));
    }

    let gain = entry.exposure_ev.exp2();
    let radiance = |value: f32| if value.is_finite() && value > 0.0 { value * gain } else { 0.0 };
    let rgba = decoded.rgba.into_iter().map(|[r, g, b, a]| [radiance(r), radiance(g), radiance(b), a]).collect();
    Ok(Arc::new(ImageRes::new(decoded.width, decoded.height, rgba, false)))
}

/// Loads starter environment `name` from folder `dir` into `registry` unless it is there already.
/// The warning to show when it can't be read (the environment is drawn as its fallback then); None for any other name
pub fn ensure_loaded(registry: &StarterRegistry, dir: Option<&Path>, name: &str) -> Option<String> {
    let entry = StarterEnvironment::find(name)?;
    if registry.get(name).is_some() {
        return None;
    }

    let loaded = match dir {
        Some(dir) => load(dir, entry),
        None => Err("the starter folder is not installed".into()),
    };
    match loaded {
        Ok(image) => {
            registry.register(name, image);
            None
        }
        Err(reason) => Some(format!("{name} is not available ({reason}): showing {} instead", entry.fallback)),
    }
}

impl Session {
    /// Loads the starter environment the project shows unless it is loaded; the warning to show when it can't be read
    pub fn load_starter_environment(&self) -> Option<String> {
        ensure_loaded(StarterRegistry::global(), self.starter_dir.as_deref(), &self.doc.project.display.environment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use texturecraft_core::starter_environment::STARTER_ENVIRONMENTS;

    fn write_hdr(dir: &Path, entry: &StarterEnvironment, value: f32) {
        let path = environment_path(dir, entry);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let (width, height) = (8, 4);
        let texels = vec![image::Rgb([value; 3]); width * height];
        let mut bytes = Vec::new();
        image::codecs::hdr::HdrEncoder::new(&mut bytes).encode(&texels, width, height).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// An entry's exposure offset scales the image once at load, so every reader sees the same light; other entries load as stored
    #[test]
    fn exposure_offset_scales_the_loaded_image() {
        let dir = tempfile::tempdir().unwrap();
        let darkened = STARTER_ENVIRONMENTS.iter().find(|entry| entry.exposure_ev < 0.0).unwrap();
        let plain = STARTER_ENVIRONMENTS.iter().find(|entry| entry.exposure_ev == 0.0).unwrap();
        write_hdr(dir.path(), darkened, 1.0);
        write_hdr(dir.path(), plain, 1.0);

        let darkened_texel = load(dir.path(), darkened).unwrap().rgba[0][0];
        let plain_texel = load(dir.path(), plain).unwrap().rgba[0][0];

        assert!(darkened_texel < plain_texel);
        assert!((plain_texel - 1.0).abs() < 0.01);
    }

    /// A missing file leaves the registry alone and says which drawn environment shows instead
    #[test]
    fn missing_file_warns_with_the_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let registry = StarterRegistry::new();
        let entry = &STARTER_ENVIRONMENTS[0];

        let warning = ensure_loaded(&registry, Some(dir.path()), entry.name).unwrap();

        assert!(warning.contains(entry.fallback));
        assert!(registry.get(entry.name).is_none());
        assert!(ensure_loaded(&registry, None, "Studio Soft").is_none());
    }
}
