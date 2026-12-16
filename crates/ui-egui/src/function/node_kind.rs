//! The Function graph's node kind: the card the framework node graph draws for a Function node.

use craft_ui::graph::{NodeHeader, NodeKind, NodeShape, PortDirection};
use craft_ui::primitives::{Draw, HAlign, PaintShape, TextRun};
use craft_ui::style::{DataColor, StyleCx, TypeRole, rgba_color};
use egui::{CornerRadius, Rect, Vec2, pos2, vec2};
use materialcraft_engine::core::FunctionNode;
use materialcraft_engine::nodes::function as functions;

use super::node_face::{self, PADDING};
use super::port_label::port_label;
use crate::graph::node_colors::NodeColors;
use crate::graph::{NODE_W, port_y};

/// The side of a Dot, centred on its position.
const DOT_SIDE: f32 = 14.0;

/// A Function node as the framework node graph draws it: a square card that shows its value or its operation's
/// symbol. Values are edited in the Properties panel, not on the node.
pub(crate) struct FunctionKind<'a> {
    node: &'a FunctionNode,
    inputs: Vec<&'a str>,
    /// The node is the graph's output node: its body takes the output colour.
    output: bool,
}

impl<'a> FunctionKind<'a> {
    /// The kind of `node`; `output` when it is its graph's output node.
    pub(super) fn new(node: &'a FunctionNode, output: bool) -> Self {
        FunctionKind { node, inputs: functions::input_identifiers(node).collect(), output }
    }

    /// The card of `node` at `pos`, in graph units: the `NODE_W` square every graph's cards share, or a small circle
    /// centred on `pos` for a Dot.
    pub(super) fn rect(node: &FunctionNode, pos: [f32; 2]) -> Rect {
        let pos = pos2(pos[0], pos[1]);
        if is_dot(node) {
            return Rect::from_center_size(pos, Vec2::splat(DOT_SIDE));
        }
        Rect::from_min_size(pos, Vec2::splat(NODE_W))
    }

    fn dot(&self) -> bool {
        is_dot(self.node)
    }

    /// The index of `node`'s output port: after every input.
    pub(crate) fn output_port_of(node: &FunctionNode) -> usize {
        functions::input_identifiers(node).count()
    }

    fn output_port(&self) -> usize {
        self.inputs.len()
    }

    /// An unknown operation, or an instance whose source graph did not load.
    fn missing(&self) -> bool {
        self.node.missing.is_some() || (self.node.instance.is_some() && !matches!(self.node.source, Some(Ok(_))))
    }
}

/// A passthrough node is drawn as a Dot.
fn is_dot(node: &FunctionNode) -> bool {
    node.op == "passthrough"
}

impl NodeKind<()> for FunctionKind<'_> {
    fn title(&self) -> &str {
        functions::node_label(self.node)
    }

    fn port_count(&self) -> usize {
        self.inputs.len() + 1
    }

    fn port_name(&self, port: usize) -> String {
        port_label(self.inputs.get(port).copied().unwrap_or("output")).to_owned()
    }

    /// Inputs down the left edge, centred on the body; the output on the right; a Dot's two ports at its middle.
    fn port_offset(&self, port: usize, node_size: Vec2) -> Vec2 {
        let output = port == self.output_port();
        let x = if output { node_size.x } else { 0.0 };
        if self.dot() {
            return vec2(x, node_size.y / 2.0);
        }
        let (index, count) = if output { (0, 1) } else { (port, self.inputs.len()) };
        vec2(x, port_y(index, count, node_size.y))
    }

    fn port_direction(&self, port: usize) -> PortDirection {
        if port == self.output_port() { PortDirection::Output } else { PortDirection::Input }
    }

    /// A press on a connected input leaves its wire alone, as the function canvas always did.
    fn port_detaches(&self, _port: usize) -> bool {
        false
    }

    fn paint_body(&self, draw: &Draw<'_>, rect: Rect, cx: &StyleCx<'_>) {
        if self.dot() {
            return;
        }
        let colors = cx.token_group::<NodeColors>();
        let body = rect;
        let mut ink = None;
        if self.output {
            let tone = DataColor::new(rgba_color(colors.function_output()));
            draw.data_fill(&PaintShape::Rect(body, CornerRadius::ZERO), tone);
            ink = Some(cx.ink_on(tone));
        }
        let shown: Option<String> = if self.missing() {
            Some(crate::i18n::tr("MISSING").to_owned())
        } else if let Some(value) = &self.node.value {
            Some(crate::graph::value_text::value_text(value))
        } else if self.node.instance.is_some() {
            Some("ƒ".to_owned())
        } else {
            Some(node_face::symbol(&self.node.op).to_owned())
        };
        if let Some(shown) = shown {
            let run = TextRun::new(shown).role(TypeRole::Heading).align(HAlign::Center).elide();
            let run = match ink {
                Some(ink) => run.color(ink),
                None => run,
            };
            draw.text(body.shrink(PADDING), &run);
        }
    }

    fn header(&self, cx: &StyleCx<'_>) -> Option<NodeHeader> {
        if self.dot() {
            return None;
        }
        let colors = cx.token_group::<NodeColors>();
        let tone = if self.missing() {
            colors.function_missing()
        } else if self.node.instance.is_some() {
            colors.header("graph_instance")
        } else {
            colors.function_category(functions::definition(&self.node.op).map_or("", |definition| definition.category))
        };
        Some(crate::graph::node_header(tone, cx))
    }

    fn port_tone(&self, _port: usize, cx: &StyleCx<'_>) -> Option<DataColor> {
        Some(DataColor::new(rgba_color(cx.token_group::<NodeColors>().port(materialcraft_engine::nodes::PortKind::Value))))
    }

    fn shape(&self) -> NodeShape {
        if self.dot() { NodeShape::Dot } else { NodeShape::Card }
    }
}
