//! The face of a Small or Tiny library tile: the picture or icon at the start of the cell with the name beside it, as
//! the reference lays those views out in columns, and a thin stripe in the entry's colour along the start edge.

use craft_behavior::IconId;
use craft_ui::primitives::{ContentPainterCx, IconSpec, PaintShape, TextRun, Wrap};
use craft_ui::style::{DataColor, TypeRole};
use egui::{CornerRadius, Rect, pos2, vec2};

/// The width of the stripe along a cell's start edge.
const STRIPE: f32 = 2.0;

/// The room between the stripe and the picture, and between the picture and the name.
const GAP: f32 = 5.0;

/// The room above and below the picture of a two-line cell.
const INSET: f32 = 2.0;

/// Leave a margin on each side so a fallback glyph fits inside the thumbnail.
const GLYPH_MARGIN_FRACTION: f32 = 0.15;

/// What a Small or Tiny cell paints beside its picture.
pub(super) struct LibraryTileFace {
    /// The entry's name.
    pub(super) name: String,
    /// The lines the name may take before it is cut: two in Small, one in Tiny.
    pub(super) lines: u8,
    /// The colour of the stripe.
    pub(super) hue: DataColor,
    /// The glyph shown when the entry has no picture.
    pub(super) icon: IconId,
}

/// Paints `face` in `rect`: the stripe, the picture `picture` paints (or the icon) in a square as tall as the cell, and
/// the name centred down the rest.
pub(super) fn paint(cx: &ContentPainterCx, rect: Rect, face: &LibraryTileFace, picture: Option<super::ThumbPainter>) {
    let side = rect.height();
    let stripe = Rect::from_min_size(rect.min, vec2(STRIPE, side));
    let inset = if face.lines > 1 { INSET } else { 0.0 };
    let square = Rect::from_min_size(pos2(stripe.right() + GAP, rect.top() + inset), vec2(side - 2.0 * inset, side - 2.0 * inset));

    cx.with_draw(|draw| draw.data_fill(&PaintShape::Rect(stripe, CornerRadius::ZERO), face.hue));
    match picture {
        Some(paint) => paint(cx, square),
        None => cx.with_draw(|draw| draw.icon(square.shrink(side * GLYPH_MARGIN_FRACTION), &IconSpec::svg(face.icon.clone()))),
    }

    let room = Rect::from_min_max(pos2(square.right() + GAP, rect.top()), rect.max);
    if room.width() <= 0.0 {
        return;
    }

    let wrap = if face.lines > 1 { Wrap::Clamp(face.lines) } else { Wrap::Elide };
    let run = TextRun::new(face.name.as_str()).role(TypeRole::Label).wrap(wrap);
    cx.with_draw(|draw| {
        let layout = draw.layout(&run, room.width());
        let top = room.center().y - layout.size().y / 2.0;
        draw.galley(pos2(room.left(), top), &layout);
    });
}
