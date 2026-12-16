//! The files of the libraries added in Settings > Libraries (images, environments and brushes, in any subfolder) as Assets tiles, read off the UI thread

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::TextureCraftApp;
use crate::shelf::Tab;

/// The path id prefix of an added library ([`crate::shelf_entry::ShelfEntry::path`]): "library:" then its name
pub(crate) const LIBRARY_PREFIX: &str = "library:";
/// How deep the folders of an added library are read
#[cfg(not(target_arch = "wasm32"))]
const MAX_FOLDER_DEPTH: usize = 6;
/// The most files one added library lists
#[cfg(not(target_arch = "wasm32"))]
const MAX_LIBRARY_FILES: usize = 5000;
/// The largest library image whose tile and hover picture are drawn, in texels (its file still imports)
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const MAX_PREVIEW_TEXELS: u64 = 8192 * 8192;
/// The largest library image file read for its tile, in bytes
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const MAX_PREVIEW_FILE_BYTES: u64 = 512 * 1024 * 1024;
/// A saved brush's file extension
#[cfg(any(test, not(target_arch = "wasm32")))]
const BRUSH_EXT: &str = "tcbrush";

/// A picture, environment or brush in an added library
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryFile {
    /// The path id of its library ([`LIBRARY_PREFIX`] then the library's name)
    pub(crate) library: String,
    /// The folders from the library's own to the file
    pub(crate) folders: Vec<String>,
    pub(crate) file: PathBuf,
    /// The file name without its extension
    pub(crate) name: String,
    pub(crate) tab: Tab,
}

impl LibraryFile {
    /// The library's name as the user gave it
    pub(crate) fn library_name(&self) -> &str {
        self.library.strip_prefix(LIBRARY_PREFIX).unwrap_or(&self.library)
    }
}

/// One reading of the added libraries
#[derive(Default)]
struct Listing {
    files: Vec<LibraryFile>,
    /// The path ids of the libraries whose folder can't be read
    missing: Vec<String>,
}

/// The added libraries' files, read on a thread whenever the libraries in Settings change or the user rescans
#[derive(Default)]
pub(crate) struct LibraryFiles {
    listing: Listing,
    /// The (name, folder) pairs `listing` (or the reading under way) is of; None: read again
    read_for: Option<Vec<(String, String)>>,
    /// The reading under way; dropping it drops its late answer
    pending: Option<std::sync::mpsc::Receiver<Listing>>,
}

impl LibraryFiles {
    /// The files listed so far
    pub(crate) fn files(&self) -> &[LibraryFile] {
        &self.listing.files
    }

    /// Whether the library with path id `segment` was added but its folder can't be read
    pub(crate) fn is_missing(&self, segment: &str) -> bool {
        self.listing.missing.iter().any(|missing| missing == segment)
    }

    /// Read every library again on the next frame
    pub(crate) fn rescan(&mut self) {
        self.read_for = None;
    }
}

/// The path id of the library named `name`
pub(crate) fn library_id(name: &str) -> String {
    format!("{LIBRARY_PREFIX}{name}")
}

/// Take in a finished reading, and start one when the added libraries changed
pub(crate) fn refresh(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let wanted: Vec<(String, String)> =
        app.ui.prefs.libraries.iter().map(|location| (location.name.trim().to_owned(), location.path.trim().to_owned())).collect();
    let files = &mut app.library_files;
    if let Some(pending) = &files.pending
        && let Ok(listing) = pending.try_recv()
    {
        files.listing = listing;
        files.pending = None;
    }

    if files.read_for.as_ref() == Some(&wanted) {
        return;
    }

    // A reading of other libraries is of no use any more
    files.pending = start(wanted.clone(), ctx.clone());
    if wanted.is_empty() || files.pending.is_none() {
        files.listing = Listing::default();
    }
    files.read_for = Some(wanted);
}

/// Read `libraries` on a thread; None when there is nothing to read or no thread starts (the browser has no folders)
#[cfg(not(target_arch = "wasm32"))]
fn start(libraries: Vec<(String, String)>, ctx: egui::Context) -> Option<std::sync::mpsc::Receiver<Listing>> {
    if libraries.is_empty() {
        return None;
    }

    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("tc-library-scan".into())
        .spawn(move || {
            if sender.send(read(&libraries)).is_ok() {
                ctx.request_repaint();
            }
        })
        .ok()?;
    Some(receiver)
}

#[cfg(target_arch = "wasm32")]
fn start(_: Vec<(String, String)>, _: egui::Context) -> Option<std::sync::mpsc::Receiver<Listing>> {
    None
}

/// Every library's files, each library sorted by file; a library whose folder can't be read is missing
#[cfg(not(target_arch = "wasm32"))]
fn read(libraries: &[(String, String)]) -> Listing {
    let mut listing = Listing::default();
    for (name, folder) in libraries {
        let root = PathBuf::from(folder);
        let id = library_id(name);
        if !root.is_absolute() || !root.is_dir() {
            listing.missing.push(id);
            continue;
        }

        let mut files = Vec::new();
        collect(&id, &root, &mut Vec::new(), &mut files);
        files.sort_by(|a, b| a.file.cmp(&b.file));
        listing.files.extend(files);
    }
    listing
}

/// The pictures, environments and brushes under `folder` (`folders` below the library's own), a few levels deep
#[cfg(not(target_arch = "wasm32"))]
fn collect(library: &str, folder: &Path, folders: &mut Vec<String>, files: &mut Vec<LibraryFile>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        if files.len() >= MAX_LIBRARY_FILES {
            return;
        }

        let path = entry.path();
        let Ok(file_type) = entry.file_type() else { continue };
        if file_type.is_dir() && folders.len() < MAX_FOLDER_DEPTH {
            folders.push(entry.file_name().to_string_lossy().into_owned());
            collect(library, &path, folders, files);
            folders.pop();
        } else if file_type.is_file()
            && let Some(tab) = tab_of(folders, &path)
        {
            let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            files.push(LibraryFile { library: library.to_owned(), folders: folders.clone(), file: path, name, tab });
        }
    }
}

/// The type a library file lists under, None for a file the shelf doesn't list: brushes by their extension; for pictures a folder named after a type decides, else HDR and EXR files are environments and the rest textures
#[cfg(any(test, not(target_arch = "wasm32")))]
fn tab_of(folders: &[String], file: &Path) -> Option<Tab> {
    let extension = file.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
    if extension == BRUSH_EXT {
        return Some(Tab::Brushes);
    }

    if !crate::web_files::IMAGE_EXTS.contains(&extension.as_str()) {
        return None;
    }

    for folder in folders.iter().rev() {
        match folder.to_lowercase().as_str() {
            "alphas" | "alpha" => return Some(Tab::Alphas),
            "environments" | "environment" => return Some(Tab::Environments),
            "textures" | "texture" => return Some(Tab::Textures),
            _ => {}
        }
    }

    Some(if matches!(extension.as_str(), "hdr" | "exr") { Tab::Environments } else { Tab::Textures })
}

/// What a click on a library file's tile does: a brush loads onto the brush; a picture is imported into the project once (a second click reuses it) and then becomes an image layer, the brush's alpha or the shown environment
pub(crate) fn activate(app: &mut TextureCraftApp, file: &LibraryFile) {
    let path = file.file.display().to_string();
    if file.tab == Tab::Brushes {
        app.run("brush.preset.load", json!({"path": path}));
        return;
    }

    // The first click imports the picture too: both are one undo step
    let since = app.session.steps_added();
    let Some(name) = imported(app, &file.file).or_else(|| app.run("resource.import", json!({"path": path}))?["name"].as_str().map(str::to_owned)) else {
        return;
    };

    match file.tab {
        Tab::Alphas => app.run("tool.brush", json!({"alpha": {"image": name}})),
        Tab::Environments => app.run("display.set", json!({"environment": format!("{}{name}", texturecraft_engine::core::project::ENV_RESOURCE_PREFIX)})),
        _ => app.run("layer.add.image", json!({"name": name})),
    };
    app.session.join_steps_since(since);
}

/// The project image already imported from `file`, if it is still there
fn imported(app: &TextureCraftApp, file: &Path) -> Option<String> {
    let project = &app.session.doc.project;
    project
        .resource_sources
        .iter()
        .find(|(name, source)| Path::new(&source.path) == file && app.session.images.contains_key(*name))
        .map(|(name, _)| name.clone())
}

/// A library picture for its tile: read and decoded on the preview worker, None when it can't be read or is too big
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn decode(file: &Path) -> Option<std::sync::Arc<texturecraft_engine::compose::ImageRes>> {
    use std::io::Read as _;

    let mut bytes = Vec::new();
    std::fs::File::open(file).and_then(|opened| opened.take(MAX_PREVIEW_FILE_BYTES + 1).read_to_end(&mut bytes)).ok()?;
    if bytes.len() as u64 > MAX_PREVIEW_FILE_BYTES {
        return None;
    }

    let decoded = texturecraft_engine::formats::decode_image_within(&bytes, MAX_PREVIEW_TEXELS).ok()?;
    Some(std::sync::Arc::new(texturecraft_engine::compose::ImageRes::new(decoded.width, decoded.height, decoded.rgba, decoded.srgb)))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn decode(_: &Path) -> Option<std::sync::Arc<texturecraft_engine::compose::ImageRes>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_folder_decides_before_the_extension() {
        let folders = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();

        assert_eq!(tab_of(&folders(&["metal"]), Path::new("rust.png")), Some(Tab::Textures));
        assert_eq!(tab_of(&folders(&[]), Path::new("sky.HDR")), Some(Tab::Environments));
        assert_eq!(tab_of(&folders(&["Alphas", "stone"]), Path::new("chip.png")), Some(Tab::Alphas));
        assert_eq!(tab_of(&folders(&["alphas"]), Path::new("soft.tcbrush")), Some(Tab::Brushes));
        assert_eq!(tab_of(&folders(&[]), Path::new("notes.txt")), None);
    }
}
