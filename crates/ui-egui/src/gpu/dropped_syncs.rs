use super::{Arc, AtomicBool, Mutex, Ordering, PoisonError, SceneSync};

/// Dropped updates kept for the next drawn view; one more releases them all and the next sync sends everything again
const MAX_DROPPED: usize = 4;

/// Scene updates whose view callback egui dropped unpainted, as it drops the shapes of a pass it discards
/// (`Context::request_discard`). The link already counts each one's work as sent, so the next prepared view applies
/// them, oldest first, before its own: sending everything again instead would restart the layer compositor on every
/// frame whose first pass is discarded, and it would never finish.
#[derive(Clone, Default)]
pub(crate) struct DroppedSyncs {
    syncs: Arc<Mutex<Vec<SceneSync>>>,
    /// The window to wake when an update is kept: an idle window draws no view to apply it, so the edit would not show
    /// until something else (a pointer move over a control, a dialog) drew a frame.
    wake: Option<egui::Context>,
}

impl DroppedSyncs {
    /// Kept updates that wake `ctx`'s window, so a view drawn in its next frame applies them.
    pub(crate) fn waking(ctx: egui::Context) -> Self {
        DroppedSyncs { syncs: Arc::default(), wake: Some(ctx) }
    }

    /// Asks the window for another frame, in which a drawn view applies the kept updates or, once they were released,
    /// the sync sends everything again.
    fn wake(&self) {
        if let Some(ctx) = &self.wake {
            ctx.request_repaint();
        }
    }

    /// Keeps `sync` for the next drawn view. With too many waiting (no view is drawn) it releases them all and raises
    /// `lost` ([`super::GpuLink::lost`]), so the next sync sends everything again.
    ///
    /// The first update kept since a view last took them wakes the window: a window that goes idle after a discarded
    /// pass would otherwise show the edit only once something else drew a frame. Later ones do not, so views that are
    /// never drawn cannot keep the window drawing.
    pub(super) fn keep(&self, sync: SceneSync, lost: &AtomicBool) {
        let (first, released) = {
            let mut syncs = self.syncs.lock().unwrap_or_else(PoisonError::into_inner);
            let first = syncs.is_empty();
            if syncs.len() < MAX_DROPPED {
                syncs.push(sync);
                (first, None)
            } else {
                (first, Some((std::mem::take(&mut *syncs), sync)))
            }
        };
        if let Some(released) = released {
            lost.store(true, Ordering::Release);
            drop(released);
        }
        if first {
            self.wake();
        }
    }

    /// The kept updates, oldest first, leaving none.
    pub(super) fn take(&self) -> Vec<SceneSync> {
        std::mem::take(&mut *self.syncs.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs passes of `ctx` until it asks for no further frame, as an idle window does.
    fn settle(ctx: &egui::Context) {
        for _ in 0..8 {
            // The output's texture changes have no renderer to go to
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        }
    }

    /// Guards #1340: an update dropped with a discarded pass is applied only by a drawn view, so the first one kept
    /// wakes an idle window; more kept before a view takes them do not, so views never drawn cannot keep it drawing
    #[test]
    fn the_first_dropped_update_wakes_an_idle_window_and_later_ones_do_not() {
        let ctx = egui::Context::default();
        let dropped = DroppedSyncs::waking(ctx.clone());
        let lost = AtomicBool::new(false);
        settle(&ctx);
        assert!(!ctx.has_requested_repaint(), "the window is idle before the drop");

        dropped.keep(SceneSync::default(), &lost);
        assert!(ctx.has_requested_repaint(), "a kept update wakes the idle window");

        settle(&ctx);
        dropped.keep(SceneSync::default(), &lost);
        assert!(!ctx.has_requested_repaint(), "updates kept while others wait do not wake it again");

        assert!(!dropped.take().is_empty());
        settle(&ctx);
        dropped.keep(SceneSync::default(), &lost);
        assert!(ctx.has_requested_repaint(), "once a view took them, the next kept update wakes it again");
    }
}
