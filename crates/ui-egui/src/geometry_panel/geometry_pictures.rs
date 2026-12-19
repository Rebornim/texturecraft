use craft::ui::primitives::textures::{ThumbnailOptions, Thumbnails};

use super::card_picture::PictureSubject;

/// A picture's key: the mesh, the texture set, what it shows, and whether the layer shows there
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PictureKey {
    pub(super) mesh: u64,
    pub(super) texture_set: usize,
    pub(super) subject: PictureSubject,
    pub(super) shown: bool,
}

/// The pictures of UV tiles and mesh parts on the Geometry mask tool's cards
pub struct GeometryPictures {
    pub(super) thumbnails: Thumbnails<PictureKey>,
}

impl GeometryPictures {
    /// The pictures of the window of `ctx`
    pub fn new(ctx: &egui::Context) -> Self {
        Self { thumbnails: Thumbnails::in_context(ctx, "geometry_pictures", ThumbnailOptions::new()) }
    }

    /// Drops the pictures of every mesh but `mesh`
    pub(crate) fn retain_mesh(&self, ctx: &egui::Context, mesh: u64) {
        self.thumbnails.retain(ctx, |key| key.mesh == mesh);
    }
}
