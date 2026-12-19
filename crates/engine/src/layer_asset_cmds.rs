//! New layers made from a library asset and put where it was dropped, one undo step each

use serde_json::{Value, json};
use texturecraft_core::{Channel, Effect, EffectKind, Fill, Layer, LayerId, LayerKind, Mask, MaskBackground, Projection, Source};
use texturecraft_paint::alphas::{self, LibraryAlpha};

use crate::commands::{CommandSpec, always, bad, channel_param, strp};
use crate::materials::Place;
use crate::session::StackTarget;
use crate::smart_mask_source::SmartMaskSource;
use crate::{Result, Session, cmd};

/// The `channel` that makes the picture the new layer's mask
const MASK_CHANNEL: &str = "mask";

/// The parameters that say where a new layer goes
const PLACE_KEYS: [&str; 4] = ["above", "below", "index", "top"];

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "layer.add.smartMask",
        "Add smart mask layer",
        [],
        None,
        "{name: smart mask id or label | path: .tcmask file, above?: layer id, inside?: with `above`, inside that folder, below?: layer id, index?, top?: true (default: above the selected layer)} → {layer} — a fill layer with the smart mask, its mask selected",
        always,
        add_smart_mask
    )]
}

/// Whether a `layer.add.image` call asks for what only [`add_picture`] does
pub(crate) fn is_placed_picture(p: &Value) -> bool {
    strp(p, "alpha").is_some() || strp(p, "channel") == Some(MASK_CHANNEL) || PLACE_KEYS.iter().any(|key| p.get(key).is_some_and(|value| !value.is_null()))
}

/// Refuses a place next to a layer that is gone or in another texture set
fn check_place(s: &Session, cmd: &str, place: Place) -> Result<()> {
    let (Place::Above(target, _) | Place::Below(target)) = place else { return Ok(()) };
    match s.doc.project.locate(target) {
        Some((ts, _, _)) if ts == s.ts() => Ok(()),
        Some(_) => Err(bad(cmd, format!("layer {} is in another texture set", target.0))),
        None => Err(bad(cmd, format!("no layer {}", target.0))),
    }
}

/// Puts a new layer at `place` in the selected texture set, inside the caller's edit and without selecting it
fn insert_at(s: &mut Session, layer: Layer, place: Place) -> Result<LayerId> {
    let ts = s.ts();
    let selected = s.selected_layer();
    let project = &mut s.doc.project;
    let (above, inside) = match place {
        Place::Selection => (selected, selected.and_then(|id| project.layer(id).ok()).is_some_and(Layer::is_group)),
        Place::Above(target, inside) => (Some(target), inside),
        Place::Below(target) => (Some(target), false),
        Place::Index(_) | Place::Top => (None, false),
    };
    let id = project.insert_layer(ts, layer, above, inside)?;

    match place {
        Place::Index(index) => project.move_layer(id, index)?,
        Place::Below(_) => {
            if let Some((_, _, index)) = project.locate(id) {
                project.move_layer(id, index.saturating_sub(1))?;
            }
        }
        Place::Selection | Place::Above(..) | Place::Top => {}
    }

    Ok(id)
}

/// Where a picture comes from
enum Picture {
    Image(String),
    Alpha(&'static LibraryAlpha),
}

impl Picture {
    fn from_params(s: &Session, cmd: &str, p: &Value) -> Result<Picture> {
        match (strp(p, "name"), strp(p, "alpha")) {
            (Some(_), Some(_)) => Err(bad(cmd, "give `name` or `alpha`, not both")),
            (Some(name), None) => crate::resource_cmds::resolve_resource_name(s, name).map(Picture::Image),
            (None, Some(alpha)) => alphas::find(alpha).map(Picture::Alpha).ok_or_else(|| bad(cmd, format!("unknown alpha `{alpha}`"))),
            (None, None) => Err(bad(cmd, "`name` or `alpha` is required")),
        }
    }

    /// What its layer is named after
    fn label(&self) -> &str {
        match self {
            Picture::Image(name) => crate::resource_cmds::image_label(name),
            Picture::Alpha(alpha) => &alpha.label,
        }
    }

    /// The image resource to read, an alpha's added inside the caller's edit
    fn resource(&self, s: &mut Session) -> Result<String> {
        match self {
            Picture::Image(name) => Ok(name.clone()),
            Picture::Alpha(alpha) => s.add_library_alpha(alpha),
        }
    }
}

/// `layer.add.image` with a place, an alpha or the mask: a new fill layer showing the picture in one channel, or masked by its gray
pub(crate) fn add_picture(s: &mut Session, p: &Value, projection: Projection) -> Result<Value> {
    const CMD: &str = "layer.add.image";
    let picture = Picture::from_params(s, CMD, p)?;
    let place = Place::from_params(p);
    check_place(s, CMD, place)?;

    let ts = s.ts();
    let channels = s.doc.project.texture_set(ts)?.channel_list();

    // None: the picture masks the layer
    let channel = match strp(p, "channel") {
        Some(MASK_CHANNEL) => None,
        _ => Some(channel_param(CMD, p, "channel")?.unwrap_or(Channel::BaseColor)),
    };
    if let Some(channel) = channel
        && !channels.contains(&channel)
    {
        return Err(bad(CMD, format!("the texture set has no {} channel", channel.label())));
    }

    let name = s.doc.project.next_layer_name(ts, picture.label());
    let added = s.edit("Add image fill", |s| {
        let source = Source::image(picture.resource(s)?);
        let id = s.doc.project.alloc_id();
        let Some(channel) = channel else {
            let effect = s.doc.project.alloc_id();
            let mut mask = Mask::new(MaskBackground::Black);
            mask.effects.push(Effect::new(effect, EffectKind::Fill { source, projection, sampling: Default::default() }));
            let layer = Layer { mask: Some(mask), ..Layer::new(id, name, LayerKind::Fill(Fill::default()), &channels) };
            return Ok((insert_at(s, layer, place)?, Some(effect)));
        };

        let mut fill = Fill { projection, ..Fill::default() };
        fill.sources.insert(channel, source);
        Ok((insert_at(s, Layer::new(id, name, LayerKind::Fill(fill), &[channel]), place)?, None))
    });

    // A failed edit takes the alpha's resource back, so its decoded picture goes too
    if added.is_err() {
        s.sync_images();
    }
    let (layer, mask_effect) = added?;
    s.select_one(ts, layer);
    s.target = mask_effect.map_or(StackTarget::Content, StackTarget::Effect);

    Ok(json!({ "layer": layer.0, "maskEffect": mask_effect.map(|effect| effect.0) }))
}

fn add_smart_mask(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "layer.add.smartMask";
    let smart_mask = SmartMaskSource::from_params(CMD, p)?;
    let place = Place::from_params(p);
    check_place(s, CMD, place)?;

    let ts = s.ts();
    let channels = s.doc.project.texture_set(ts)?.channel_list();
    let name = s.doc.project.next_layer_name(ts, "Fill layer");
    let id = s.edit("Add smart mask layer", |s| {
        let id = s.doc.project.alloc_id();
        insert_at(s, Layer::new(id, name, LayerKind::Fill(Fill::default()), &channels), place)?;
        smart_mask.put_on(s, id)?;
        Ok(id)
    })?;

    smart_mask.decode_images(s);
    s.select_one(ts, id);
    s.target = StackTarget::Mask;

    Ok(json!({ "layer": id.0 }))
}
