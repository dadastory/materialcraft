//! Native ray-traced viewport. The cook and the window share one wgpu device.
mod geometry;
mod map_texture;
mod render_error;
mod source;
mod uniform;
mod viewport_frame;

use std::sync::Arc;

use materialcraft_nodes::atomic::MaterialInput;
use wgpu::util::DeviceExt;

use crate::{Lighting, Scene, Settings};
use geometry::Geometry;
use map_texture::MapTexture;

pub use render_error::RenderError;
pub use viewport_frame::ViewportFrame;

const CHANNELS: usize = 8;
const WORKGROUP_SIDE: u32 = 8;
const FRAME_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

pub struct GpuViewport {
    device: wgpu::Device,
    queue: wgpu::Queue,
    health: crate::DeviceHealth,
    pipeline: wgpu::ComputePipeline,
    unpack: wgpu::ComputePipeline,
    geometry: Option<Geometry>,
    maps: [Option<MapTexture>; CHANNELS],
    empty: wgpu::TextureView,
    sampler: wgpu::Sampler,
    environment_sampler: wgpu::Sampler,
    environment: Option<(std::sync::Weak<Lighting>, wgpu::TextureView)>,
    frames: [Option<ViewportFrame>; 2],
}

impl GpuViewport {
    pub fn available(device: &wgpu::Device, adapter: &wgpu::Adapter) -> bool {
        let info = adapter.get_info();
        let limits = device.limits();
        let backend = info.backend == wgpu::Backend::Vulkan
            || cfg!(windows) && info.backend == wgpu::Backend::Dx12
            || cfg!(target_os = "macos") && info.backend == wgpu::Backend::Metal;
        backend
            && (info.device_type != wgpu::DeviceType::Cpu || std::env::var_os("MATERIALCRAFT_COMPUTE").is_some_and(|mode| mode == "gpu"))
            && !std::env::var_os("MATERIALCRAFT_COMPUTE").is_some_and(|mode| mode == "cpu")
            && adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
            && limits.max_storage_buffers_per_shader_stage >= 4
            && limits.max_storage_textures_per_shader_stage >= 1
            && limits.max_sampled_textures_per_shader_stage >= (CHANNELS + 1) as u32
            && limits.max_samplers_per_shader_stage >= 2
            && limits.max_compute_invocations_per_workgroup >= WORKGROUP_SIDE * WORKGROUP_SIDE
    }

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, health: crate::DeviceHealth) -> Self {
        let pipeline = |label, source: &'static str, entry_point| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: None,
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let sampler = |address_mode_v| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        Self {
            device: device.clone(),
            queue: queue.clone(),
            health,
            pipeline: pipeline(
                "3D material viewport",
                concat!(include_str!("gpu_viewport/rays.wgsl"), include_str!("gpu_viewport/shade.wgsl")),
                "render_viewport",
            ),
            unpack: pipeline("Viewport resident plane to texture", include_str!("gpu_viewport/convert.wgsl"), "unpack_map"),
            geometry: None,
            maps: std::array::from_fn(|_| None),
            empty: map_texture::texture(device, [1; 2], 1).create_view(&Default::default()),
            sampler: sampler(wgpu::AddressMode::Repeat),
            environment_sampler: sampler(wgpu::AddressMode::ClampToEdge),
            environment: None,
            frames: [None, None],
        }
    }

    /// Features that still need the exact CPU renderer.
    pub fn supports(settings: &Settings) -> bool {
        use materialcraft_geom::view::Shader;
        !settings.wireframe && settings.ao_rays == 0 && settings.key_light == 0.0 && !settings.shadows && settings.look.shader != Shader::MeshInfo
    }

    /// Uses resident cook buffers directly. Only CPU-generated maps need an upload.
    pub fn render(
        &mut self,
        scene: &Arc<Scene>,
        maps: [Option<MaterialInput<'_>>; CHANNELS],
        light: &Arc<Lighting>,
        settings: &Settings,
        size: [u32; 2],
    ) -> Result<ViewportFrame, RenderError> {
        self.render_with_memory(scene, maps, light, settings, size, || None)
    }

    /// Include the presentation adapter's latest (total, free) byte counts for large map sets.
    pub fn render_with_memory(
        &mut self,
        scene: &Arc<Scene>,
        maps: [Option<MaterialInput<'_>>; CHANNELS],
        light: &Arc<Lighting>,
        settings: &Settings,
        size: [u32; 2],
        memory: impl FnOnce() -> Option<(u64, u64)>,
    ) -> Result<ViewportFrame, RenderError> {
        let limit = self.device.limits().max_texture_dimension_2d;
        if !self.health.is_ok() || !Self::supports(settings) || size.into_iter().any(|side| side == 0 || side > limit) {
            return Err(RenderError::Unsupported);
        }

        let frame_slot = self
            .frames
            .iter()
            .position(|f| f.as_ref().is_some_and(|f| f.reusable() && f.size == size))
            .or_else(|| self.frames.iter().position(|f| f.as_ref().is_none_or(ViewportFrame::reusable)))
            .ok_or(RenderError::Timeout)?;

        // Displayed frames own their output, so release obsolete maps before allocating replacements
        for (old, input) in self.maps.iter_mut().zip(maps) {
            if !input.is_some_and(|input| old.as_ref().is_some_and(|map| map.matches(input))) {
                *old = None;
            }
        }

        // Account for every missing channel before queuing the first texture write
        let missing = self.maps.iter().zip(maps).filter_map(|(old, input)| {
            let input = input?;
            old.is_none().then(|| (input.size(), matches!(input, MaterialInput::Host(_))))
        });
        let reserved = || self.device.generate_allocator_report().map(|report| report.total_reserved_bytes);
        if let Err(error) = map_texture::admit(missing, memory, reserved) {
            self.maps.fill_with(|| None);
            return Err(error);
        }

        let mut encoder = self.device.create_command_encoder(&Default::default());
        if self.geometry.as_ref().is_none_or(|geometry| !geometry.matches(scene)) {
            self.geometry = Geometry::new(&self.device, scene);
        }
        let geometry = self.geometry.as_ref().ok_or(RenderError::Unsupported)?;
        let mut map_flags = 0;
        let mut converted = std::array::from_fn::<_, CHANNELS, _>(|_| None);
        for (index, input) in maps.iter().copied().enumerate() {
            if let Some(input) = input {
                map_flags |= 1 << index;
                if self.maps[index].is_none() {
                    converted[index] = Some(MapTexture::new(&self.device, &self.queue, &mut encoder, &self.unpack, input).ok_or(RenderError::Unsupported)?);
                }
            }
        }
        let lighting = Arc::downgrade(light);
        if self.environment.as_ref().is_none_or(|(owner, _)| !owner.ptr_eq(&lighting)) {
            self.environment = None;
            let first = light.specular.first().ok_or(RenderError::Unsupported)?;
            let texture = map_texture::texture(&self.device, [first.width, first.height], light.specular.len() as u32);
            for (mip, level) in light.specular.iter().enumerate() {
                let pixels: Vec<u16> = level.data.iter().flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 1.0].map(map_texture::half)).collect();
                map_texture::upload(&self.queue, &texture, mip as u32, 0, [level.width, level.height], &pixels);
            }
            self.environment = Some((lighting, texture.create_view(&Default::default())));
        }
        let (_, environment) = self.environment.as_ref().ok_or(RenderError::Unsupported)?;
        let uniforms = uniform::make(scene, light, settings, size, map_flags, geometry.node_count);
        let params = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Viewport camera and material"),
            contents: bytemuck::cast_slice(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let frame = self.frames[frame_slot].get_or_insert_with(|| ViewportFrame::new(&self.device, &self.queue, &self.health, size));
        if frame.size != size {
            *frame = ViewportFrame::new(&self.device, &self.queue, &self.health, size);
        }
        let bindings = [
            params.as_entire_binding(),
            geometry.nodes.as_entire_binding(),
            geometry.vertices.as_entire_binding(),
            geometry.triangles.as_entire_binding(),
            wgpu::BindingResource::TextureView(&frame.view),
            wgpu::BindingResource::Sampler(&self.sampler),
            wgpu::BindingResource::Sampler(&self.environment_sampler),
            wgpu::BindingResource::TextureView(environment),
        ];
        let entries: Vec<_> = bindings
            .into_iter()
            .chain(converted.iter().zip(&self.maps).map(|(new, old)| {
                let selected = new.as_ref().or(old.as_ref());
                wgpu::BindingResource::TextureView(selected.map_or(&self.empty, |map| &map.view))
            }))
            .enumerate()
            .map(|(index, resource)| wgpu::BindGroupEntry { binding: index as u32, resource })
            .collect();
        let binding = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D viewport inputs"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        {
            let mut compute = encoder.begin_compute_pass(&Default::default());
            compute.set_pipeline(&self.pipeline);
            compute.set_bind_group(0, &binding, &[]);
            compute.dispatch_workgroups(size[0].div_ceil(WORKGROUP_SIDE), size[1].div_ceil(WORKGROUP_SIDE), 1);
        }
        let submission = self.queue.submit([encoder.finish()]);

        // Wait on the worker before publishing or reusing writable textures
        if !crate::gpu_wait::wait(&self.health, &self.device, submission, FRAME_WAIT, || false) {
            return Err(if self.health.is_ok() { RenderError::Timeout } else { RenderError::Unsupported });
        }

        for (new, old) in converted.into_iter().zip(&mut self.maps) {
            if new.is_some() {
                *old = new;
            }
        }
        Ok(frame.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_gpu_device::{Preference, Request};
    use craft_texture::{Image, Kind};

    #[test]
    fn viewport_shades_the_maps_and_keeps_a_displayed_frame_unchanged() {
        let _adapter_test = crate::NATIVE_ADAPTER_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Ok(instance) = craft_gpu_device::native_instance() else { return };
        let Ok(device) = craft_gpu_device::open(&instance, None, &Preference::Auto, &Request::default()) else { return };
        if !device.adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS) {
            return;
        }

        let mut gpu = GpuViewport::new(&device.device, &device.queue, device.health.clone());
        let scene = Arc::new(Scene::builtin("sphere"));
        let light = Arc::new(Lighting::new("studio"));
        let red = Image::filled(16, 16, Kind::Color, [0.8, 0.1, 0.1, 1.0]);
        let blue = Image::filled(16, 16, Kind::Color, [0.1, 0.1, 0.8, 1.0]);
        let mut maps = [None; CHANNELS];
        let settings = Settings::default();
        maps[0] = Some(MaterialInput::Host(&red));
        let first = gpu.render(&scene, maps, &light, &settings, [64, 64]).unwrap();
        maps[0] = Some(MaterialInput::Host(&blue));
        let second = gpu.render(&scene, maps, &light, &settings, [64, 64]).unwrap();
        let first = first.read_rgba8().unwrap();
        let second = second.read_rgba8().unwrap();
        let center = (32 * 64 + 32) * 4;
        assert!(first[center] > first[center + 2], "the old displayed frame was overwritten");
        assert!(second[center + 2] > second[center], "the new material did not reach the viewport");
        let cpu = crate::render(&scene, &crate::Maps { base_color: Some(red), ..Default::default() }, &light, &settings, 64, 64);
        assert!(first[center..center + 3].iter().zip(&cpu[center..center + 3]).all(|(gpu, cpu)| gpu.abs_diff(*cpu) <= 8));
    }
}
