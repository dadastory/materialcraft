//! The 8-bit pixels the 2D view draws for an image

use materialcraft_engine::View2d;
use materialcraft_engine::image::{Image, Kind};

/// 8-bit RGBA of `image` as the view's settings show it: the chosen channel, and brighter when
/// the values are read as linear light
pub(super) fn display_pixels(image: &Image, view: &View2d) -> Vec<u8> {
    let mut pixels = crate::graph_pixels::rgba8(image, view.srgb);

    let Some(channel) = isolated_channel(&view.channel).filter(|_| image.kind() == Kind::Color) else { return pixels };

    for pixel in pixels.as_chunks_mut::<4>().0 {
        let value = pixel[channel];
        pixel.copy_from_slice(&[value, value, value, u8::MAX]);
    }
    pixels
}

/// Sample the centre of each provisional display pixel from the last rendered RGBA image.
/// All four channels come from the same texel, including its original alpha.
pub(super) fn resize_preview(pixels: &[u8], from: [u32; 2], to: [u32; 2]) -> Vec<u8> {
    let [width, height] = to.map(|side| side as usize);
    let source_width = from[0] as usize;
    let columns: Vec<_> = (0..to[0]).map(|x| source_pixel(x, from[0], to[0]) as usize).collect();
    let source = pixels.as_chunks::<4>().0;
    let mut resized = Vec::with_capacity(width * height);
    let mut previous = None;
    for y in 0..height {
        let row = source_pixel(y as u32, from[1], to[1]) as usize;
        if previous == Some(row) {
            resized.extend_from_within(resized.len() - width..);
        } else {
            let start = row * source_width;
            let texels = &source[start..start + source_width];
            resized.extend(columns.iter().map(|&x| texels[x]));
            previous = Some(row);
        }
    }
    resized.into_flattened()
}

/// Source texel at the centre of a display pixel on an axis with nonzero lengths
pub(super) fn source_pixel(at: u32, source: u32, display: u32) -> u32 {
    (((2 * u64::from(at) + 1) * u64::from(source)) / (2 * u64::from(display))) as u32
}

/// The index of the single channel `channel` names; `None` for all of them
pub(super) fn isolated_channel(channel: &str) -> Option<usize> {
    match channel {
        "r" => Some(0),
        "g" => Some(1),
        "b" => Some(2),
        "a" => Some(3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color() -> Image {
        Image::filled(2, 1, Kind::Color, [0.2, 0.4, 0.6, 0.5])
    }

    #[test]
    fn encoded_graph_colors_keep_their_stored_levels_in_the_preview() {
        let image = Image::filled(1, 1, Kind::Color, [0.2, 0.4, 0.8, 1.0]);
        assert_eq!(display_pixels(&image, &View2d::default()), [51, 102, 204, 255]);
    }

    #[test]
    fn a_single_channel_is_shown_as_opaque_gray() {
        let all = display_pixels(&color(), &View2d::default());

        for (channel, index) in [("r", 0), ("g", 1), ("b", 2), ("a", 3)] {
            let pixels = display_pixels(&color(), &View2d { channel: channel.into(), ..View2d::default() });
            assert_eq!(pixels[..4], [all[index], all[index], all[index], 255], "{channel}");
        }
    }

    #[test]
    fn values_read_as_linear_are_shown_brighter_and_alpha_is_untouched() {
        let encoded = display_pixels(&color(), &View2d::default());
        let linear = display_pixels(&color(), &View2d { srgb: false, ..View2d::default() });

        assert!((0..3).all(|channel| linear[channel] > encoded[channel]), "{linear:?} {encoded:?}");
        assert_eq!(linear[3], encoded[3]);

        let gray = Image::filled(1, 1, Kind::Gray, [0.5, 0.0, 0.0, 0.0]);
        assert_eq!(display_pixels(&gray, &View2d::default())[0], 128);
        assert_eq!(display_pixels(&gray, &View2d { srgb: false, ..View2d::default() })[0], 188);
    }
}
