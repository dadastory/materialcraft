//! Lettering over the 2D and 3D pictures.

use craft_theme::TypeStyle;
use craft_ui::fonts::FontRef;
use craft_ui::primitives::{ContentPainterCx, DocRun, DocText};
use craft_ui::style::DataColor;
use egui::{Align2, Color32, Pos2, Shape, vec2};

use crate::data_colors::{ViewportInk, color32};

/// Writes `text` at `at` in `style` and `ink.text`, with a one-point shadow copy first when `shadow`: the one path
/// for lettering over both pictures.
pub(crate) fn write(painter: &ContentPainterCx<'_>, ink: &ViewportInk, at: Pos2, anchor: Align2, text: &str, style: TypeStyle, shadow: bool) {
    let lay = |color: Color32| {
        let runs = [DocRun::new(text, FontRef::proportional(), style.size, DataColor::new(color))];
        painter.layout(&DocText::new(&runs)).galley
    };

    let letters = color32(ink.text);
    let galley = lay(letters);
    let min = anchor.anchor_size(at, galley.size()).min;
    let mut shapes = Vec::with_capacity(2);
    if shadow {
        let dark = color32(ink.text_shadow);
        shapes.push(Shape::galley(min + vec2(1.0, 1.0), lay(dark), dark));
    }
    shapes.push(Shape::galley(min, galley, letters));
    painter.data_shapes(shapes);
}
