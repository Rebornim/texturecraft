//! The worker thread side of [`super::environment_job`]: filters one environment after another until none waits

use std::sync::{Arc, Mutex, PoisonError};

use texturecraft_engine::compose::ImageRes;
use texturecraft_render::ibl::PreparedEnvironment;

use super::environment_key::EnvKey;

/// Filters an environment: its name and its image, if it shows one
pub(super) type Prepare = Arc<dyn Fn(&str, Option<&ImageRes>) -> PreparedEnvironment + Send + Sync>;

/// Asks for a frame once a result is ready
pub(super) type Wake = Arc<dyn Fn() + Send + Sync>;

/// An environment to filter and the image it shows
pub(super) type Request = (EnvKey, Option<Arc<ImageRes>>);

/// What the UI thread and the worker share
#[derive(Default)]
pub(super) struct WorkerState {
    /// The environment the worker is filtering, if it runs
    pub(super) running: Option<EnvKey>,
    /// The one to filter next: a newer request replaces it
    pub(super) pending: Option<Request>,
    /// Results the UI thread has not picked up yet
    pub(super) done: Vec<(EnvKey, Arc<PreparedEnvironment>)>,
}

/// Filters `request`, then each request that arrived meanwhile, until none waits
pub(super) fn run(state: &Mutex<WorkerState>, prepare: &Prepare, wake: &Wake, mut request: Request) {
    loop {
        let (key, image) = request;
        let prepared = Arc::new(prepare(&key.name, image.as_deref()));
        drop(image);
        let mut shared = state.lock().unwrap_or_else(PoisonError::into_inner);
        shared.done.push((key, prepared));
        let next = shared.pending.take();
        shared.running = next.as_ref().map(|(key, _)| key.clone());
        drop(shared);
        wake();
        match next {
            Some(next) => request = next,
            None => return,
        }
    }
}
