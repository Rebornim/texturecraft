//! Which environment the viewport filters: its name and the identity of the image it shows

use std::sync::{Arc, Weak};

use texturecraft_engine::compose::ImageRes;

/// An environment by name and image identity (a re-imported or reloaded image differs); the weak pointer keeps the address from being reused
#[derive(Clone, Debug)]
pub(super) struct EnvKey {
    pub(super) name: String,
    image: Option<Weak<ImageRes>>,
}

impl EnvKey {
    pub(super) fn new(name: &str, image: Option<&Arc<ImageRes>>) -> EnvKey {
        EnvKey { name: name.to_owned(), image: image.map(Arc::downgrade) }
    }
}

impl PartialEq for EnvKey {
    fn eq(&self, other: &EnvKey) -> bool {
        self.name == other.name
            && match (&self.image, &other.image) {
                (Some(a), Some(b)) => Weak::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}
