use super::overlay::OverlayInk;

/// A line drawn over the frame, its ends as fractions of the frame from its top-left corner
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OverlayLine {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub color: OverlayInk,
    /// Points
    pub width: f32,
    /// How much of the ink's opacity the line keeps: a grid line fades toward the grid's edge
    pub share: f32,
}
