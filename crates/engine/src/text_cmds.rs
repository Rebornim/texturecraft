//! Text: an image resource drawn from text in an installed font (or a built-in one), to stamp
//! with the brush as its alpha or to place as a decal.

use serde_json::{Value, json};
use texturecraft_formats::sanitize_resource_name;
use texturecraft_paint::text::{MAX_TEXELS_PER_EM, MIN_TEXELS_PER_EM, render_text};

use crate::commands::{CommandSpec, always, bad, color_param, f32p, strp};
use crate::{Result, Session, cmd};

// A text image is imported as a resource image, so it fits the largest one
const _: () = assert!(texturecraft_paint::text::MAX_TEXT_SIDE == texturecraft_formats::MAX_IMAGE_SIZE);

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("text.fonts", "List fonts", [], None, "{} — the installed font families with their styles, and the built-in ones", always, |_, _| Ok(fonts())),
        cmd!(
            "resource.text",
            "Add text",
            [],
            None,
            "{text (lines split at \\n), font?: family (text.fonts; default a common sans-serif), style?: e.g. Bold (default Regular), size?: 8..1024 texels per em (default 256), color?: [r,g,b] linear or \"#rrggbb\" sRGB (default white), name?} — draws the text as an image resource with an alpha (white for tool.brush {alpha: {image}}, colored for layer.add.decal)",
            always,
            add_text
        ),
        cmd!(
            "text.font.import",
            "Import font",
            [],
            None,
            "{path: a .ttf, .otf, .ttc or .otc file, dir: the fonts folder to copy it into} — copies the font under a free name and lists its families in text.fonts from now on; returns {path, families}",
            always,
            import_font
        ),
    ]
}

/// Fonts bundled with the app (egui's), used when nothing is installed or in the browser.
#[cfg(not(target_arch = "wasm32"))]
const BUILT_IN: [(&str, &[u8]); 2] = [("Ubuntu Light", epaint_default_fonts::UBUNTU_LIGHT), ("Hack", epaint_default_fonts::HACK_REGULAR)];
/// The built-in fonts' names, in [`provide_built_in_fonts`]'s order.
#[cfg(target_arch = "wasm32")]
const BUILT_IN_NAMES: [&str; 2] = ["Ubuntu Light", "Hack"];
#[cfg(target_arch = "wasm32")]
static BUILT_IN_SOURCE: std::sync::OnceLock<fn() -> [&'static [u8]; 2]> = std::sync::OnceLock::new();

/// The web build's built-in fonts, Ubuntu Light and Hack, from `source`. The browser app already carries egui's faces
/// (deflated, for its download budget), so it says where to get them instead of the engine embedding a second, raw
/// copy. `source` runs once, when text first needs a built-in font. Only the first call counts.
#[cfg(target_arch = "wasm32")]
pub fn provide_built_in_fonts(source: fn() -> [&'static [u8]; 2]) {
    let _ = BUILT_IN_SOURCE.set(source);
}

/// The built-in fonts: names and bytes. On the web the bytes are empty without [`provide_built_in_fonts`].
#[cfg(target_arch = "wasm32")]
fn built_in() -> [(&'static str, &'static [u8]); 2] {
    static BYTES: std::sync::OnceLock<[&'static [u8]; 2]> = std::sync::OnceLock::new();
    let bytes = match BUILT_IN_SOURCE.get() {
        Some(source) => *BYTES.get_or_init(*source),
        None => [&[] as &[u8], &[]],
    };
    [(BUILT_IN_NAMES[0], bytes[0]), (BUILT_IN_NAMES[1], bytes[1])]
}

#[cfg(not(target_arch = "wasm32"))]
fn built_in() -> [(&'static str, &'static [u8]); 2] {
    BUILT_IN
}

/// Families tried, in order, when no font is asked for.
#[cfg(not(target_arch = "wasm32"))]
const DEFAULT_FAMILIES: [&str; 6] = ["Arial", "Segoe UI", "Helvetica", "Liberation Sans", "DejaVu Sans", "Noto Sans"];
/// The style names of a family's plain face, picked when the asked style is missing
#[cfg(not(target_arch = "wasm32"))]
const REGULAR_STYLES: [&str; 4] = ["Regular", "Normal", "Book", "Roman"];
/// Largest font file read.
#[cfg(not(target_arch = "wasm32"))]
const MAX_FONT_BYTES: u64 = 128 << 20;

#[cfg(not(target_arch = "wasm32"))]
fn installed() -> &'static [texturecraft_formats::fonts::FontFace] {
    static FONTS: std::sync::OnceLock<Vec<texturecraft_formats::fonts::FontFace>> = std::sync::OnceLock::new();
    FONTS.get_or_init(texturecraft_formats::fonts::system_fonts)
}

/// The faces of the fonts imported since the installed ones were read (`text.font.import`)
#[cfg(not(target_arch = "wasm32"))]
static IMPORTED: std::sync::Mutex<Vec<texturecraft_formats::fonts::FontFace>> = std::sync::Mutex::new(Vec::new());

/// The installed faces and the imported ones, sorted by family then style
#[cfg(not(target_arch = "wasm32"))]
fn faces() -> Vec<texturecraft_formats::fonts::FontFace> {
    let mut faces = installed().to_vec();
    if let Ok(imported) = IMPORTED.lock() {
        faces.extend(imported.iter().cloned());
    }
    faces.sort();
    faces.dedup_by(|a, b| a.family == b.family && a.style == b.style);
    faces
}

/// The file extensions of the font files `text.font.import` takes
#[cfg(not(target_arch = "wasm32"))]
const FONT_EXTENSIONS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

#[cfg(not(target_arch = "wasm32"))]
fn import_font(_: &mut Session, params: &Value) -> Result<Value> {
    const CMD: &str = "text.font.import";
    let source = std::path::PathBuf::from(strp(params, "path").ok_or_else(|| bad(CMD, "`path` (a font file) is required"))?);
    let dir = std::path::PathBuf::from(strp(params, "dir").ok_or_else(|| bad(CMD, "`dir` (the fonts folder) is required"))?);
    let extension = source.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !FONT_EXTENSIONS.contains(&extension.as_str()) {
        return Err(bad(CMD, format!("`{}` is not a font file ({})", source.display(), FONT_EXTENSIONS.join(", "))));
    }

    let size = std::fs::metadata(&source).map_err(|error| bad(CMD, format!("cannot read `{}`: {error}", source.display())))?.len();
    if size > MAX_FONT_BYTES {
        return Err(bad(CMD, format!("`{}` is too large", source.display())));
    }

    if texturecraft_formats::fonts::faces_of(&source).unwrap_or_default().is_empty() {
        return Err(bad(CMD, format!("`{}` holds no font this app can read", source.display())));
    }

    std::fs::create_dir_all(&dir).map_err(|error| bad(CMD, format!("cannot create `{}`: {error}", dir.display())))?;
    let stem = source.file_stem().and_then(|stem| stem.to_str()).unwrap_or("Font");
    let target = crate::library_cmds::free_path(&dir, stem, &extension);
    std::fs::copy(&source, &target).map_err(|error| bad(CMD, format!("cannot copy `{}`: {error}", source.display())))?;

    let added = texturecraft_formats::fonts::faces_of(&target).unwrap_or_default();
    let mut families: Vec<String> = added.iter().map(|face| face.family.clone()).collect();
    families.dedup();
    if let Ok(mut imported) = IMPORTED.lock() {
        imported.extend(added);
    }

    Ok(json!({ "path": target.display().to_string(), "families": families }))
}

#[cfg(target_arch = "wasm32")]
fn import_font(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad("text.font.import", "the browser has no fonts folder"))
}

fn fonts() -> Value {
    #[cfg(not(target_arch = "wasm32"))]
    let families = {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for face in faces() {
            match out.last_mut() {
                Some((family, styles)) if *family == face.family => styles.push(face.style),
                _ => out.push((face.family, vec![face.style])),
            }
        }
        out
    };
    #[cfg(target_arch = "wasm32")]
    let families: Vec<(String, Vec<String>)> = Vec::new();
    json!({
        "installed": families.into_iter().map(|(family, styles)| json!({"family": family, "styles": styles})).collect::<Vec<_>>(),
        "builtIn": built_in().map(|(name, _)| name),
    })
}

/// The bytes and face index of `family` in `style` (a regular face when the style is missing),
/// or the first default family installed, else the built-in font.
fn font_bytes(family: Option<&str>, style: Option<&str>) -> Result<(std::borrow::Cow<'static, [u8]>, u32)> {
    let same_name = |left: &str, right: &str| left.eq_ignore_ascii_case(right);
    let built_in = built_in();
    if let Some((_, bytes)) = built_in.iter().find(|(name, _)| family.is_some_and(|wanted| same_name(wanted, name))) {
        return Ok((std::borrow::Cow::Borrowed(bytes), 0));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let faces = faces();
        let pick = |family: &str| {
            let family_faces: Vec<_> = faces.iter().filter(|face| same_name(&face.family, family)).collect();
            let found = style.and_then(|wanted| family_faces.iter().find(|face| same_name(&face.style, wanted)));
            found
                .or_else(|| family_faces.iter().find(|face| REGULAR_STYLES.iter().any(|regular| same_name(&face.style, regular))))
                .or(family_faces.first())
                .copied()
        };
        let face = match family {
            Some(family_name) => Some(pick(family_name).ok_or_else(|| bad("resource.text", format!("no font family `{family_name}` (see text.fonts)")))?),
            None => DEFAULT_FAMILIES.iter().find_map(|default_family| pick(default_family)),
        };

        if let Some(face) = face {
            let size = std::fs::metadata(&face.path).map(|metadata| metadata.len()).unwrap_or(u64::MAX);
            if size > MAX_FONT_BYTES {
                return Err(bad("resource.text", format!("{} is too large", face.path.display())));
            }

            let bytes = std::fs::read(&face.path).map_err(|error| bad("resource.text", format!("cannot read {}: {error}", face.path.display())))?;
            return Ok((std::borrow::Cow::Owned(bytes), face.index));
        }
    }

    #[cfg(target_arch = "wasm32")]
    let _ = style;
    match family {
        Some(family_name) => Err(bad("resource.text", format!("no font family `{family_name}` (see text.fonts)"))),
        None => Ok((std::borrow::Cow::Borrowed(built_in[0].1), 0)),
    }
}

fn add_text(session: &mut Session, params: &Value) -> Result<Value> {
    const DEFAULT_TEXELS_PER_EM: f32 = 256.0;
    const MAX_LABEL_CHARS: usize = 32;

    let command = "resource.text";
    let text = strp(params, "text").ok_or_else(|| bad(command, "`text` is required"))?;
    let (font, face_index) = font_bytes(strp(params, "font"), strp(params, "style"))?;
    let texels_per_em = f32p(params, "size").unwrap_or(DEFAULT_TEXELS_PER_EM).clamp(MIN_TEXELS_PER_EM, MAX_TEXELS_PER_EM);

    let image = render_text(&font, face_index, text, texels_per_em).map_err(|error| bad(command, error))?;
    drop(font);

    let srgb_bytes = color_param(command, params, "color")?
        .unwrap_or([1.0; 3])
        .map(|channel| (texturecraft_texel::linear_to_srgb(channel.clamp(0.0, 1.0)) * 255.0).round() as u8);
    let (width, height) = (image.width, image.height);
    let png_bytes = texturecraft_formats::coverage_png(width, height, &image.coverage, srgb_bytes).map_err(|error| bad(command, error.to_string()))?;
    drop(image);

    let label: String = strp(params, "name").unwrap_or_else(|| text.lines().next().unwrap_or_default()).chars().take(MAX_LABEL_CHARS).collect();

    // Treat the label as text before the importer extracts a basename
    let file_name = sanitize_resource_name(&format!("Text {}.png", label.trim()));

    let name = session.import_resource_bytes(&file_name, png_bytes)?;

    Ok(json!({ "name": name, "width": width, "height": height }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn text_resource_name_keeps_the_label_across_a_slash() {
        let mut session = crate::sample_session(128, 32).unwrap();

        let resource = crate::execute(&mut session, "resource.text", &json!({"text": "1/2", "font": "Hack", "size": 16})).unwrap();

        assert_eq!(resource["name"], "Text_1_2.png");
    }

    #[test]
    fn text_resource_name_keeps_the_explicit_label_across_separators() {
        let mut session = crate::sample_session(128, 32).unwrap();

        let resource =
            crate::execute(&mut session, "resource.text", &json!({"text": "Plan", "name": "plan\\detail/page", "font": "Hack", "size": 16})).unwrap();

        assert_eq!(resource["name"], "Text_plan_detail_page.png");
    }
}
