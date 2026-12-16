//! Material graph node kinds and their data colours.

use craft_behavior::IconId;
use craft_ui::{
    graph::{NodeFooter, NodeHeader, NodeKind, NodeShape, PortDirection},
    primitives::{Draw, IconSpec, TextRun, Thumbnails},
    style::{Corners, DataColor, StyleCx, SurfaceKind},
};
use materialcraft_engine::{
    core::{Node, NodeId},
    eval::Port,
};
use std::cell::OnceCell;
use std::sync::Arc;

use crate::{MaterialCraftApp, graph::node_colors::NodeColors, thumbs::NodeThumb};

/// The side of a node card: every card of every graph type is this square.
pub(crate) const NODE_W: f32 = 100.0;
pub(crate) const HEADER_HEIGHT: f32 = 18.0;
/// The height of the resolution caption under a card.
pub(crate) const FOOTER_HEIGHT: f32 = 14.0;
pub(crate) const PORT_GAP: f32 = 18.0;
pub(crate) const DOT_DIAMETER: f32 = 14.0;

/// Where port `index` of `count` on one edge of a square card of `side` sits, from the card's top: centred below the
/// header band, `PORT_GAP` apart, closer when that many do not fit.
pub(crate) fn port_y(index: usize, count: usize, side: f32) -> f32 {
    let room = side - HEADER_HEIGHT;
    let gap = PORT_GAP.min(room / count.max(1) as f32);
    HEADER_HEIGHT + (room - count as f32 * gap) * 0.5 + gap * 0.5 + index as f32 * gap
}

/// The header band every graph type's cards share, in `tone`: a white, centred title, elided when too long, and no
/// icon. An overlay band keeps its title, white over a dark shadow, while it clears under the pointer.
pub(crate) fn node_header(tone: craft_theme::Rgba, cx: &StyleCx<'_>) -> NodeHeader {
    let title = DataColor::new(craft_ui::style::rgba_color(cx.token_group::<NodeColors>().header_title()));
    NodeHeader::new(DataColor::new(craft_ui::style::rgba_color(tone)), HEADER_HEIGHT).ink(title).centered().keeps_title()
}

/// A material graph node rendered by the framework graph.
pub(crate) struct MaterialKind {
    title: String,
    def: String,
    ins: Arc<[Port]>,
    outs: Arc<[Port]>,
    footer: Option<String>,
    tooltip: Option<String>,
    texture: OnceCell<Option<(egui::TextureId, egui::Rect)>>,
    value: Option<String>,
    status: Option<String>,
    dot: bool,
    disabled: bool,
}

impl NodeKind<()> for MaterialKind {
    fn title(&self) -> &str {
        &self.title
    }
    fn port_count(&self) -> usize {
        self.ins.len() + self.outs.len()
    }
    fn port_name(&self, port: usize) -> String {
        self.ins.get(port).or_else(|| self.outs.get(port.saturating_sub(self.ins.len()))).map_or_else(String::new, |p| p.label.clone())
    }
    fn port_direction(&self, port: usize) -> PortDirection {
        if port < self.ins.len() { PortDirection::Input } else { PortDirection::Output }
    }
    fn port_offset(&self, port: usize, size: egui::Vec2) -> egui::Vec2 {
        let input = port < self.ins.len();
        let (count, index) = if input { (self.ins.len(), port) } else { (self.outs.len(), port - self.ins.len()) };
        let y = if self.dot { size.y * 0.5 } else { port_y(index, count, size.y) };
        egui::vec2(if input { 0.0 } else { size.x }, y)
    }
    fn port_tone(&self, port: usize, cx: &StyleCx<'_>) -> Option<DataColor> {
        let kind = self.ins.get(port).or_else(|| self.outs.get(port.saturating_sub(self.ins.len())))?.kind;
        Some(DataColor::new(craft_ui::style::rgba_color(cx.token_group::<NodeColors>().port(kind))))
    }
    fn header(&self, cx: &StyleCx<'_>) -> Option<NodeHeader> {
        if self.dot {
            return None;
        }
        let header = node_header(cx.token_group::<NodeColors>().header(&self.def), cx);
        // Over a picture the band lies on its top and clears under the pointer, so the whole picture shows.
        Some(if self.texture.get().is_some_and(Option::is_some) { header.overlay() } else { header })
    }
    fn footer(&self) -> Option<NodeFooter<'_>> {
        self.footer.as_deref().map(|text| NodeFooter::new(text, FOOTER_HEIGHT).below())
    }
    fn shape(&self) -> NodeShape {
        if self.dot { NodeShape::Dot } else { NodeShape::Card }
    }
    fn tooltip(&self) -> Option<String> {
        self.tooltip.clone()
    }
    fn paint_body(&self, draw: &Draw<'_>, rect: egui::Rect, cx: &StyleCx<'_>) {
        let image_inset = cx.tokens.space.gap.tight;
        let text_inset = cx.tokens.space.gap.inline;
        if let Some((id, uv)) = self.texture.get().copied().flatten() {
            draw.surface(rect.shrink(image_inset), SurfaceKind::Well, Corners::All);
            if self.disabled {
                draw.faded(1.0 - craft_theme::Opacity::DISABLED, |draw| draw.texture(rect.shrink(image_inset * 2.0), id, uv));
            } else {
                draw.texture(rect.shrink(image_inset * 2.0), id, uv);
            }
        } else if let Some(value) = &self.value {
            draw.surface(rect.shrink(text_inset), SurfaceKind::Well, Corners::All);
            draw.text(rect.shrink(text_inset * 2.0), &TextRun::new(value.clone()));
        } else if let Some(status) = &self.status {
            let icon = if status == "warning" { "warning" } else { "hourglass-medium" };
            draw.icon(rect.shrink(text_inset), &IconSpec::svg(IconId::new(icon)));
        }
    }
}

impl MaterialKind {
    /// Card, wire and automation port indices all list inputs before outputs.
    pub(super) fn ports(&self) -> impl Iterator<Item = (&Port, bool)> {
        self.ins.iter().map(|port| (port, false)).chain(self.outs.iter().map(|port| (port, true)))
    }

    /// Build the graph face from a node and the evaluated port lists.
    pub(crate) fn new(app: &MaterialCraftApp, node: &Node, ins: Arc<[Port]>, outs: Arc<[Port]>) -> Self {
        let result = crate::cook::display_node(app, node.id);
        let image = result.and_then(|r| r.outputs.first()).and_then(materialcraft_engine::eval::NodeOutput::image_info);
        let graph = app.session.graph().ok();
        let bits = result.map_or_else(|| graph.as_ref().map_or("16", |g| g.format.bits()), |r| r.base.format.bits());
        let footer = image.map(|([w, h], kind)| format!("{w}x{h} - {}{bits}", if kind == materialcraft_engine::image::Kind::Gray { "L" } else { "C" }));
        let value = result.and_then(|r| r.outputs.first()).and_then(materialcraft_engine::eval::NodeOutput::ready_value).map(super::value_text::value_text);
        let status = result
            .map(|r| if r.error.is_some() { "warning".to_string() } else { "".to_string() })
            .filter(|s| !s.is_empty())
            .or_else(|| result.is_none().then(|| "hourglass".to_string()));
        let title = super::node_style::node_label(node);
        let tooltip = tooltip(app, node);
        Self {
            title,
            def: node.def.clone(),
            ins,
            outs,
            footer,
            tooltip,
            texture: OnceCell::new(),
            value,
            status,
            dot: node.def == "dot",
            disabled: node.disabled,
        }
    }

    /// Request a node picture only when the graph builds its visible row.
    pub(crate) fn prepare_thumbnail(&self, app: &MaterialCraftApp, ctx: &egui::Context, id: NodeId, store: &Thumbnails<NodeThumb>) {
        self.texture.get_or_init(|| {
            let result = crate::cook::display_node(app, id)?;
            let output = result.outputs.first()?;
            if let materialcraft_engine::eval::NodeOutput::DeviceValue(value) = output {
                if app.graph.inspected_node == Some(id) {
                    let ctx = ctx.clone();
                    value.request_host(move || ctx.request_repaint());
                }
                return None;
            }

            if !super::node_style::shows_preview(&self.outs) {
                return None;
            }
            output.image_info()?;
            let key = NodeThumb { cook: result.key, port: 0 };
            let state = app.thumbs.node_face(ctx, store, &key, output);
            state.shown().map(|texture| (texture.id, texture.uv()))
        });
    }

    /// The node card's document rectangle, a `NODE_W` square with its top-left corner at `pos`; a Dot centred on it.
    pub(crate) fn rect(&self, pos: [f32; 2]) -> egui::Rect {
        let position = egui::pos2(pos[0], pos[1]);
        if self.dot {
            return egui::Rect::from_center_size(position, egui::vec2(DOT_DIAMETER, DOT_DIAMETER));
        }
        egui::Rect::from_min_size(position, egui::vec2(NODE_W, NODE_W))
    }
}

/// The localized description of a node or its cook error.
fn tooltip(app: &MaterialCraftApp, node: &Node) -> Option<String> {
    if let Some(error) = crate::cook::display_node(app, node.id).and_then(|result| result.error.as_ref()) {
        return Some(error.clone());
    }
    // The hint names the node over its description.
    let description = materialcraft_engine::nodes::find(&node.def).map(|definition| crate::i18n::tr(definition.description).to_string());
    description.filter(|text| !text.is_empty()).map(|text| format!("{}\n{text}", super::node_style::node_label(node)))
}
