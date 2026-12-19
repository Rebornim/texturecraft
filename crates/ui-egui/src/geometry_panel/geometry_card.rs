use craft::behavior::{Metrics, Sense};
use craft::ui::contract::{Access, Common, Component, Cx, MeasureCx, PaintUi, Role};
use craft::ui::primitives::{ContentPainterCx, PaintShape, StrokePlace, StrokeWidth};
use craft::ui::style::{ComponentStyle, StyleColor, StyleCx, UiTokens};
use egui::{CornerRadius, Rect, Response, Vec2, vec2};

/// Paints a card's picture into the rect it gets
type Paint = Box<dyn Fn(&ContentPainterCx<'_>, Rect)>;

#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub(crate) struct GeometryCardStyle {
    #[style(metrics)]
    metrics: Metrics,
    /// The card where the layer shows, and where it is hidden
    shown_fill: StyleColor,
    hidden_fill: StyleColor,
    edge: StyleColor,
    hovered_edge: StyleColor,
    corner: CornerRadius,
}

/// The frame and picture of a UV tile or mesh part. Only the pointer uses it: the checkbox on the card is what the
/// keyboard and a screen reader get, and a click anywhere else on the card does the same.
#[derive(craft::ui::contract::Component)]
#[component(content_painter, sample = sample_card)]
pub(crate) struct GeometryCard {
    #[common]
    common: Common,
    shown: bool,
    /// The edge round the picture
    padding: f32,
    picture: Paint,
}

impl GeometryCard {
    pub(crate) fn new(shown: bool, padding: f32, picture: impl Fn(&ContentPainterCx<'_>, Rect) + 'static) -> Self {
        GeometryCard { common: Common::new(), shown, padding, picture: Box::new(picture) }
    }
}

fn sample_card() -> GeometryCard {
    GeometryCard::new(true, 6.0, |_, _| {})
}

impl Component for GeometryCard {
    const ROLE: Role = Role::GROUP;
    const ALT_ROLES: &'static [Role] = &[Role::None];
    const PARTS: bool = false;
    const STOPS: bool = false;
    const OVERLAYS: bool = false;
    const SHOWS_LABEL: bool = false;
    type Style = GeometryCardStyle;
    type Output = Response;

    fn style(cx: &StyleCx<'_>, _: GeometryCardStyleKey) -> GeometryCardStyle {
        let colors = &cx.tokens.color;
        GeometryCardStyle {
            metrics: Metrics::new(),
            shown_fill: cx.color(colors.surface.canvas),
            hidden_fill: cx.color(colors.surface.panel),
            edge: cx.color(colors.line.divider),
            hovered_edge: cx.color(colors.text.faint),
            corner: UiTokens::corner(cx.tokens.shape.radius.surface),
        }
    }

    fn measure(&mut self, _: &MeasureCx<'_, Self>) -> Vec2 {
        Vec2::ZERO
    }

    fn sense(&self) -> Sense {
        Sense::CLICK
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let (card, padding) = (PaintShape::Rect(cx.rect, cx.style.corner), vec2(self.padding, self.padding));
        {
            let draw = ui.draw();
            draw.fill(&card, if self.shown { cx.style.shown_fill } else { cx.style.hidden_fill });
            let edge = if cx.response.hovered() { cx.style.hovered_edge } else { cx.style.edge };
            draw.stroke_placed(&card, StrokePlace::Inside, StrokeWidth::Thin, edge);
        }

        let picture = Rect::from_min_size(cx.rect.min + padding, Vec2::splat(cx.rect.width() - 2.0 * self.padding));
        (self.picture)(&ui.content_painter(cx), picture);
    }

    fn access(&self, access: &mut Access, _: &Cx<'_, Self>) {
        access.role(Role::None);
    }

    fn finish(self, cx: Cx<'_, Self>) -> Response {
        cx.response.clone()
    }
}
