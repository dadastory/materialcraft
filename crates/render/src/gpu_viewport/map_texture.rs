use std::sync::Arc;

use craft_texture::{Image, Kind};
use materialcraft_nodes::atomic::MaterialInput;
use wgpu::util::DeviceExt;

use super::{RenderError, WORKGROUP_SIDE, source::Source};
use crate::compute::material_device::resident_plane;

pub(super) const MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

// Every channel becomes RGBA16Float, including scalar inputs
// Queue writes keep their staging data until the frame is submitted
pub(super) fn fits(missing: impl Iterator<Item = ([u32; 2], bool)>, available: impl FnOnce() -> u64) -> bool {
    const TEXEL_BYTES: u64 = size_of::<[u16; 4]>() as u64;
    const STANDARD_MAP_BYTES: u64 = 4096 * 4096 * TEXEL_BYTES;
    // One standard map uploaded from the host: its texture plus a staging copy with 256-byte-aligned rows
    const STANDARD_UPLOAD_BYTES: u64 = 2 * STANDARD_MAP_BYTES;
    let mut largest = 0;
    let mut working = 0_u64;
    for ([width, height], upload) in missing {
        let row = u64::from(width) * TEXEL_BYTES;
        let bytes = row.saturating_mul(u64::from(height));
        largest = largest.max(bytes);
        working = working.saturating_add(bytes);
        if upload {
            let staging = row.next_multiple_of(u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)).saturating_mul(u64::from(height));
            working = working.saturating_add(staging);
        }
    }

    // Several standard maps together can still exceed what a single one needs
    largest <= STANDARD_MAP_BYTES && working <= STANDARD_UPLOAD_BYTES || working <= available()
}

// The first reading is queried asynchronously. Its absence is not a refusal of the map set
pub(super) fn admit(
    missing: impl Iterator<Item = ([u32; 2], bool)>,
    memory: impl FnOnce() -> Option<(u64, u64)>,
    reserved: impl FnOnce() -> Option<u64>,
) -> Result<(), RenderError> {
    let mut pending = false;
    let fits = fits(missing, || {
        let reserved = reserved();
        let memory = memory();
        pending = memory.is_none();
        crate::compute::headroom(memory, reserved)
    });
    match (fits, pending) {
        (true, _) => Ok(()),
        (false, true) => Err(RenderError::MemoryPending),
        (false, false) => Err(RenderError::Unsupported),
    }
}

pub(super) struct MapTexture {
    source: Source,
    size: [u32; 2],
    kind: Kind,
    pub view: wgpu::TextureView,
}

impl MapTexture {
    pub fn matches(&self, input: MaterialInput<'_>) -> bool {
        self.size == input.size()
            && self.kind == input.kind()
            && match (&self.source, input) {
                (Source::Host(owner), MaterialInput::Host(image)) => owner.matches(image),
                (Source::Device(owner), MaterialInput::Device(image)) => owner.ptr_eq(&Arc::downgrade(&image.plane)),
                _ => false,
            }
    }

    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::ComputePipeline,
        input: MaterialInput<'_>,
    ) -> Option<Self> {
        let size = input.size();
        let kind = input.kind();
        let limit = device.limits().max_texture_dimension_2d;
        if size.into_iter().any(|side| side == 0 || side > limit) {
            return None;
        }

        let texture = texture(device, size, 1);
        let view = texture.create_view(&Default::default());
        let source = match input {
            MaterialInput::Device(image) => {
                let (pixels, layout) = resident_plane(image, device)?;
                let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Viewport material map layout"),
                    contents: bytemuck::cast_slice(&[size[0], size[1], layout, 0]),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Viewport material map"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: pixels.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) },
                    ],
                });
                let mut compute = encoder.begin_compute_pass(&Default::default());
                compute.set_pipeline(pipeline);
                compute.set_bind_group(0, &bindings, &[]);
                compute.dispatch_workgroups(size[0].div_ceil(WORKGROUP_SIDE), size[1].div_ceil(WORKGROUP_SIDE), 1);
                Source::Device(Arc::downgrade(&image.plane))
            }
            MaterialInput::Host(image) => {
                upload_host(queue, &texture, image);
                Source::Host(image.backing())
            }
        };
        Some(Self { source, size, kind, view })
    }
}

pub(super) fn texture(device: &wgpu::Device, size: [u32; 2], mips: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Viewport source texture"),
        size: extent(size),
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: MAP_FORMAT,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
        view_formats: &[],
    })
}

pub(super) fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d { width, height, depth_or_array_layers: 1 }
}

pub(super) fn half(sample: f32) -> u16 {
    let limit = half::f16::MAX.to_f32();
    half::f16::from_f32(sample.clamp(-limit, limit)).to_bits()
}

fn upload_host(queue: &wgpu::Queue, texture: &wgpu::Texture, image: &Image) {
    // Stream small row groups without expanding the whole packed source on the host
    let width = image.width();
    const ROWS_PER_UPLOAD: u32 = 32;
    let channels = image.kind().channels();
    let mut row = 0;
    let group_samples = (width * ROWS_PER_UPLOAD * 4) as usize;
    let mut pixels = Vec::with_capacity(group_samples);
    image.visit_float_samples(|samples| {
        for p in samples.chunks_exact(channels) {
            if channels == 1 {
                let gray = half(p[0]);
                pixels.extend_from_slice(&[gray, gray, gray, half(1.0)]);
            } else {
                pixels.extend(p.iter().copied().map(half));
            }
            if pixels.len() == group_samples {
                upload(queue, texture, 0, row, [width, ROWS_PER_UPLOAD], &pixels);
                row += ROWS_PER_UPLOAD;
                pixels.clear();
            }
        }
    });
    if row < image.height() {
        upload(queue, texture, 0, row, [width, image.height() - row], &pixels);
    }
}

pub(super) fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, mip_level: u32, y: u32, size: [u32; 2], pixels: &[u16]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level, origin: wgpu::Origin3d { x: 0, y, z: 0 }, aspect: wgpu::TextureAspect::All },
        bytemuck::cast_slice(pixels),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * size_of::<[u16; 4]>() as u32), rows_per_image: None },
        extent(size),
    );
}

#[test]
fn large_maps_charge_every_new_texture_and_the_host_uploads_together() {
    let device = ([8192; 2], false);
    let host = ([8192; 2], true);
    let room_for_two = || 1 << 30;

    assert!(fits([device, device].into_iter(), room_for_two));
    assert!(fits([host].into_iter(), room_for_two));
    assert!(!fits([device, host].into_iter(), room_for_two));
    assert!(!fits([device].into_iter(), || 0));
    assert!(fits([([2048; 2], true)].into_iter(), || 0));
    assert!(fits(std::iter::empty(), || 0));
}

#[test]
fn standard_maps_together_are_charged_against_the_reading() {
    const MIB: u64 = 1 << 20;
    const GIB: u64 = 1 << 30;
    let two_4k_uploads = || [([4096; 2], true), ([4096; 2], true)].into_iter();
    let asked = std::cell::Cell::new(0);
    let low = || {
        asked.set(asked.get() + 1);
        256 * MIB
    };

    assert!(!fits(two_4k_uploads(), low));
    assert_eq!(asked.get(), 1, "the batch consults the headroom");

    let reserved = || Some(0);
    let sampled = std::cell::Cell::new(false);
    let sufficient = || {
        sampled.set(true);
        Some((32 * GIB, 16 * GIB))
    };
    assert_eq!(admit(two_4k_uploads(), sufficient, reserved), Ok(()));
    assert!(sampled.get());
    assert_eq!(admit(two_4k_uploads(), || Some((32 * GIB, GIB)), reserved), Err(RenderError::Unsupported));
    assert_eq!(admit(two_4k_uploads(), || None, reserved), Err(RenderError::MemoryPending));

    asked.set(0);
    assert!(fits([([2048; 2], true)].into_iter(), low));
    assert!(fits([([4096; 2], true)].into_iter(), low));
    assert_eq!(asked.get(), 0, "a single standard map keeps the fast path");
}

#[test]
fn a_large_set_waits_for_its_first_reading_and_is_refused_only_on_a_confirmed_shortfall() {
    const GIB: u64 = 1 << 30;
    let large = || [([8192; 2], true)].into_iter();
    let reserved = || Some(0);

    assert_eq!(admit(large(), || None, reserved), Err(RenderError::MemoryPending));
    assert_eq!(admit(large(), || Some((32 * GIB, 16 * GIB)), reserved), Ok(()));
    assert_eq!(admit(large(), || Some((32 * GIB, GIB)), reserved), Err(RenderError::Unsupported));

    // A standard map set never needs a reading
    let sampled = std::cell::Cell::new(false);
    let memory = || {
        sampled.set(true);
        None
    };
    assert_eq!(admit([([2048; 2], true)].into_iter(), memory, reserved), Ok(()));
    assert!(!sampled.get());
}
