//! The groups of the Properties panel: each opens and closes by its own title, and a menu or a command opens or closes them all. The page titles (Fill, Symmetry, Material) are no groups and stay as they are

use std::collections::HashMap;

use craft::ui::contract::{Bind, BodyCx, Inner, Show as _, ShowContainer as _};
use craft::ui::menu::MenuItem;
use craft::ui::sections::{Section, SectionOutput};
use egui::{AsIdSalt, Context, Id, Ui};

use crate::host_groups::HostGroups;
use crate::i18n::tr;

/// The open state of every group shown in a Properties panel, kept in egui's memory for the session
#[derive(Clone, Default)]
pub(crate) struct PropertyGroups {
    /// The project the hosts show: its layer ids mean nothing in another one
    project: u64,
    /// The host whose body is running
    current: Option<Id>,
    /// Each panel (docked or popup) on each selection
    hosts: HashMap<Id, HostGroups>,
}

impl PropertyGroups {
    /// Runs `edit` on the state of the window `ctx`
    fn edit<R>(ctx: &Context, edit: impl FnOnce(&mut PropertyGroups) -> R) -> R {
        ctx.data_mut(|data| edit(data.get_temp_mut_or_default(Id::unique("property_groups"))))
    }
}

/// Runs `body` as the contents of the Properties panel `host` of `project`: the groups it shows open and close together
pub(crate) fn in_panel<R>(ui: &mut Ui, host: Id, project: u64, body: impl FnOnce(&mut Ui) -> R) -> R {
    let (viewport, pass) = (ui.ctx().viewport_id(), ui.ctx().cumulative_pass_nr());
    PropertyGroups::edit(ui.ctx(), |groups| {
        if groups.project != project {
            *groups = PropertyGroups { project, ..Default::default() };
        }
        groups.current = Some(host);
        groups.hosts.entry(host).or_default().shown = Some((viewport, pass));
    });

    let result = body(ui);
    PropertyGroups::edit(ui.ctx(), |groups| groups.current = None);
    result
}

/// Opens or closes every group of the Properties panels on screen
pub(crate) fn set_shown(ctx: &Context, open: bool) {
    let shown: Vec<(Id, HostGroups)> = PropertyGroups::edit(ctx, |groups| groups.hosts.iter().map(|(id, host)| (*id, host.clone())).collect());
    for (id, host) in shown {
        // A command can run before this pass reaches the panel: the last pass counts too
        if host.shown.is_some_and(|(viewport, pass)| pass + 1 >= ctx.cumulative_pass_nr_for(viewport)) {
            set_all(ctx, id, open);
        }
    }
}

/// Opens or closes every group of the panel `host`
fn set_all(ctx: &Context, host: Id, open: bool) {
    PropertyGroups::edit(ctx, |groups| groups.hosts.entry(host).or_default().set_all(open));
    ctx.request_repaint();
}

/// The menu rows Open all groups and Close all groups of the panel `host`
pub(crate) fn rows_of(ui: &mut Ui, host: Id) {
    for (label, open) in [(tr("Open all groups"), true), (tr("Close all groups"), false)] {
        if MenuItem::new(label).show(ui).ran {
            set_all(ui.ctx(), host, open);
        }
    }
}

/// The panel whose body is running (None outside Properties)
pub(crate) fn current_host(ui: &Ui) -> Option<Id> {
    PropertyGroups::edit(ui.ctx(), |groups| groups.current)
}

/// What a foldable card that keeps its own open state starts from: whether it is open, and a number that changes with each Open all or Close all, which the card takes into its id to start again
pub(crate) fn card_start(ui: &Ui, open: bool) -> (bool, u32) {
    PropertyGroups::edit(ui.ctx(), |groups| {
        groups.current.and_then(|host| groups.hosts.get(&host)).map_or((open, 0), |host| (host.all.unwrap_or(open), host.round))
    })
}

/// A section shown as a group of the Properties panel
pub(crate) trait GroupSection {
    /// Shows the section as the group `key` of the panel, open at first when `open`; elsewhere as a plain section
    fn show_group<R>(self, ui: &mut Ui, key: impl AsIdSalt, open: bool, body: impl FnMut(&mut Ui, &mut BodyCx<'_>) -> R) -> Inner<SectionOutput, R>;
}

impl GroupSection for Section<'_> {
    fn show_group<R>(self, ui: &mut Ui, key: impl AsIdSalt, open: bool, body: impl FnMut(&mut Ui, &mut BodyCx<'_>) -> R) -> Inner<SectionOutput, R> {
        let Some(host) = current_host(ui) else { return self.initially_open(open).show(ui, body) };

        let group = ui.scope_id().with(key);
        let before = PropertyGroups::edit(ui.ctx(), |groups| groups.hosts.entry(host).or_default().is_open(group, open));
        let mut now = before;
        let shown = self.open(Bind::bound(&mut now)).menu(move |ui, _| rows_of(ui, host)).show(ui, body);
        if now != before {
            PropertyGroups::edit(ui.ctx(), |groups| groups.hosts.entry(host).or_default().set(group, now));
        }
        shown
    }
}
