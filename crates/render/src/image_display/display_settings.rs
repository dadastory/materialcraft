/// How the 2D view shows a material image: the same choices its host display pixels follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DisplaySettings {
    /// The one channel a color image shows as opaque gray; `None` shows all of them
    pub channel: Option<u32>,
    /// The stored values are shown as they are; otherwise they are read as linear light and encoded
    pub srgb: bool,
    /// The stored color already carries its alpha
    pub premultiplied: bool,
    /// Transparent pixels are composed over opaque black, and over the background image when one is given
    pub black_backdrop: bool,
    /// Source pixels per picture texel along each axis, before the device's texture limit raises it
    pub factor: u32,
}
