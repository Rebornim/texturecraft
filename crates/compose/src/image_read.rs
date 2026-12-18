use texturecraft_core::{ImageColorSpace, NormalFormat};

/// How a source reads its image
#[derive(Clone, Copy)]
pub(crate) struct ImageRead {
    pub normal_format: NormalFormat,
    pub color_space: ImageColorSpace,
}
