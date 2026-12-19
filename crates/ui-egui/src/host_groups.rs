//! The open groups of one Properties panel on one selection

use std::collections::HashMap;

use egui::{Id, ViewportId};

/// Which groups of one panel are open: the last Open all or Close all, and the groups opened or closed by themselves since
#[derive(Clone, Default)]
pub(crate) struct HostGroups {
    /// The window and the pass that showed the panel last
    pub(crate) shown: Option<(ViewportId, u64)>,
    /// What Open all or Close all left every group at (None: neither has run)
    pub(crate) all: Option<bool>,
    /// How often either has run
    pub(crate) round: u32,
    one_by_one: HashMap<Id, bool>,
}

impl HostGroups {
    /// Whether `group` is open; `at_first` is its state before anything opened or closed it
    pub(crate) fn is_open(&self, group: Id, at_first: bool) -> bool {
        self.one_by_one.get(&group).copied().or(self.all).unwrap_or(at_first)
    }

    pub(crate) fn set(&mut self, group: Id, open: bool) {
        self.one_by_one.insert(group, open);
    }

    /// Opens or closes every group, also those not shown yet
    pub(crate) fn set_all(&mut self, open: bool) {
        self.one_by_one.clear();
        self.all = Some(open);
        self.round = self.round.wrapping_add(1);
    }
}
