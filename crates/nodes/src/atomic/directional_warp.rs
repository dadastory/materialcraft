use super::ATOMIC;
use super::input_resize::sampled_input;
use crate::{CookContext, CookResult, NodeDefinition, node};
use craft_texture::{Image, Kind, Limits};
use materialcraft_core::OutputFormat;
use std::future::Future;

/// The destination grid is the size of the intensity map. The source can have a larger grid.
#[derive(Clone, Copy)]
pub struct WarpSampling {
    pub step: [f32; 2],
    pub tiling: [bool; 2],
    pub destination: OutputFormat,
}

impl WarpSampling {
    pub(super) const BASE_RESOLUTION: f32 = 256.0;

    pub fn new(width: u32, height: u32, intensity: f32, angle: f32, tiling: [bool; 2], destination: OutputFormat) -> Self {
        let radians = angle * std::f32::consts::TAU;
        // The quarter turn rounds in radians before evaluating the sine
        let component = |phase: f32| crate::function::truncate_float(f64::from(phase).sin());
        let direction = if radians == 0.0 { [1.0, 0.0] } else { [component(radians + std::f32::consts::FRAC_PI_2), component(radians)] };
        let strength = intensity / Self::BASE_RESOLUTION;
        let (width, height) = (width as f32, height as f32);
        let shorter = width.min(height);
        let step = [direction[0] * strength * (shorter / width), direction[1] * strength * (shorter / height)];
        Self { step, tiling, destination }
    }
}

pub type WarpDispatch<'a> = dyn FnMut(&Image, &Image, WarpSampling) -> Result<Option<Image>, String> + 'a;

pub(super) fn definition() -> NodeDefinition {
    node("directional_warp", "Directional warp", ATOMIC)
        .desc("Offsets the input along a direction, by an intensity map.")
        .atomic()
        .any_in("input", "Input")
        .gray_in("intensity_input", "Intensity input")
        .float("intensity", "Intensity", 10.0, 0.0, 64.0)
        .angle("angle", "Warp angle", 0.0)
        .any_out()
        .cook(directional_warp)
}

fn directional_warp(context: &CookContext) -> CookResult {
    directional_warp_with(context, &mut |_, _, _| Ok(None))
}

pub fn directional_warp_with(context: &CookContext, dispatch: &mut WarpDispatch<'_>) -> CookResult {
    let target = [context.w, context.h].map(|side| side.clamp(1, craft_texture::MAX_SIDE));
    let tiling = context.tiling_axes();
    let (image, format) = sampled_input(context, 0);
    let (map, map_format) = sampled_input(context, 1);
    let map = map.to_gray();
    let same_size = [map.width(), map.height()] == target;
    let sampling = WarpSampling::new(target[0], target[1], context.f("intensity"), context.f("angle"), tiling, context.format);
    if same_size && let Some(output) = dispatch(&image, &map, sampling)? {
        return Ok(vec![output]);
    }
    let source_uv = |x, y| warped_uv(x, y, target, &map, map_format, sampling);
    if let Some(source) = crate::texture_sampler::NormalizedGray::new(&image, [context.w, context.h]) {
        return Ok(vec![Image::gray(context.w, context.h, |x, y| source.sample(source_uv(x, y), tiling))]);
    }
    Ok(vec![Image::generate(context.w, context.h, image.kind(), |x, y| crate::texture_sampler::sample(&image, source_uv(x, y), tiling, format, None))])
}

fn warped_uv(x: u32, y: u32, target: [u32; 2], map: &Image, format: OutputFormat, sampling: WarpSampling) -> [f32; 2] {
    let (u, v) = ((x as f32 + 0.5) / target[0] as f32, (y as f32 + 0.5) / target[1] as f32);
    let amount = if [map.width(), map.height()] == target {
        map.get_gray(i64::from(x), i64::from(y), false)
    } else {
        crate::texture_sampler::sample(map, [u, v], sampling.tiling, format, None)[0]
    };
    [sampling.step[0].mul_add(amount, u), sampling.step[1].mul_add(amount, v)]
}

/// Generate and store bounded spans, so neither a wide row nor destination rounding monopolizes the browser.
async fn sliced_image<F: Future<Output = bool>>(
    size: (u32, u32),
    kind: Kind,
    format: Option<OutputFormat>,
    proceed: &mut impl FnMut() -> F,
    pixel: impl Fn(u32, u32) -> [f32; 4],
) -> Result<Image, String> {
    let (w, h) = size;
    let limits = Limits::default();
    let mut data = Vec::new();
    data.try_reserve_exact(limits.check(w, h, kind).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    for y in 0..h {
        for start in (0..w).step_by(512) {
            if !proceed().await {
                return Err("cook cancelled".into());
            }
            for x in start..(start + 512).min(w) {
                let value = pixel(x, y);
                let stored = format.map_or(value, |format| crate::output_precision::store_pixel(value, format));
                data.extend_from_slice(&stored[..kind.channels()]);
            }
        }
    }
    let image = Image::from_data(w, h, kind, data, &limits).map_err(|e| e.to_string())?;
    Ok(image.with_integer_sampling(format.is_some_and(crate::output_precision::integer_sampling)))
}

async fn sliced_input<F: Future<Output = bool>>(
    context: &CookContext<'_>,
    port: usize,
    target: (u32, u32),
    proceed: &mut impl FnMut() -> F,
) -> Result<(Image, OutputFormat), String> {
    let Some(input) = context.input(port) else { return Ok((Image::filled(1, 1, Kind::Gray, [0.0; 4]), context.format)) };
    let mut image = input.clone();
    let mut format = context.input_formats.get(port).copied().unwrap_or(if image.integer_sampling() { OutputFormat::U16 } else { OutputFormat::F32 });
    if super::input_resize::direct_sample((image.width(), image.height()), target) {
        return Ok((image, format));
    }
    let storage = super::input_resize::working_format(format, context.format);
    let tiling = context.tiling_axes();
    while (image.width(), image.height()) != target {
        let size = crate::texture_sampler::next_filter_size((image.width(), image.height()), target);
        let inv = [1.0 / size.0 as f32, 1.0 / size.1 as f32];
        image = sliced_image(size, image.kind(), Some(storage), proceed, |x, y| {
            let uv = [(x as f32 + 0.5) * inv[0], (y as f32 + 0.5) * inv[1]];
            crate::texture_sampler::sample(&image, uv, tiling, format, None)
        })
        .await?;
        format = storage;
    }
    Ok((image, format))
}

/// Cook a directional warp at authored size, including input mips and output precision, on a cooperative host.
pub async fn directional_warp_sliced<F: Future<Output = bool>>(context: &CookContext<'_>, mut proceed: impl FnMut() -> F) -> CookResult {
    let target = craft_texture::clamp_size(context.w, context.h);
    let (image, format) = sliced_input(context, 0, target, &mut proceed).await?;
    let (map, map_format) = sliced_input(context, 1, target, &mut proceed).await?;
    let map = if map.is_gray() {
        map
    } else {
        sliced_image((map.width(), map.height()), Kind::Gray, None, &mut proceed, |x, y| [map.get_gray(x.into(), y.into(), false); 4]).await?
    };
    let tiling = context.tiling_axes();
    let sampling = WarpSampling::new(target.0, target.1, context.f("intensity"), context.f("angle"), tiling, context.format);
    let packed = crate::texture_sampler::NormalizedGray::new_sliced(&image, [target.0, target.1], &mut proceed).await?;
    let output = sliced_image(target, image.kind(), Some(context.format), &mut proceed, |x, y| {
        let uv = warped_uv(x, y, [target.0, target.1], &map, map_format, sampling);
        match &packed {
            Some(gray) => [gray.sample(uv, tiling); 4],
            None => crate::texture_sampler::sample(&image, uv, tiling, format, None),
        }
    })
    .await?;
    Ok(vec![output])
}
