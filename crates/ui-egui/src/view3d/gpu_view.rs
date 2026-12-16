use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui_wgpu::{RenderState, wgpu};
use materialcraft_engine::{eval::NodeOutput, nodes::atomic::MaterialInput};
use materialcraft_render::gpu_viewport::{GpuViewport, RenderError, ViewportFrame};

mod finished;
mod memory_check;
mod memory_wait;
mod pending;

use finished::Finished;
use memory_check::MemoryCheck;
use memory_wait::MemoryWait;
use pending::Pending;

use super::viewport_job::ViewportJob;
use crate::MaterialCraftApp;

pub(super) struct GpuView {
    display: RenderState,
    pub(super) health: materialcraft_render::DeviceHealth,
    viewport: Option<GpuViewport>,
    pending: Option<Pending>,
    shown: Option<ViewportFrame>,
    texture: Option<egui::TextureId>,
    declined: Option<u64>,
    retry: Option<(u64, Instant)>,
    memory_wait: MemoryWait,
}

/// Only bypass a finished CPU frame if a retry can actually replace it.
/// Ambient occlusion, for example, is only restored when the camera rests.
fn retry_frame(retry: &mut Option<(u64, Instant)>, key: u64, ctx: &egui::Context, view: &materialcraft_engine::View3d, moving: bool) -> bool {
    if retry.is_none_or(|(pose, _)| pose != key) {
        return false;
    }

    if !GpuViewport::supports(&super::frame::frame_settings(view, 1, !moving)) {
        *retry = None;
        return false;
    }

    deadline_reached(*retry, key, ctx)
}

fn deadline_reached(retry: Option<(u64, Instant)>, key: u64, ctx: &egui::Context) -> bool {
    let Some((_, deadline)) = retry.filter(|(pose, _)| *pose == key) else { return false };
    if let Some(wait) = deadline.checked_duration_since(Instant::now()) {
        ctx.request_repaint_after(wait);
        return false;
    }

    true
}

impl GpuView {
    pub fn new(display: &RenderState) -> Option<Self> {
        GpuViewport::available(&display.device, &display.adapter).then(|| Self {
            display: display.clone(),
            health: materialcraft_render::DeviceHealth::new(),
            viewport: None,
            pending: None,
            shown: None,
            texture: None,
            declined: None,
            retry: None,
            memory_wait: MemoryWait::default(),
        })
    }

    pub fn available(&self) -> bool {
        !self.display.is_device_lost() && self.health.is_ok()
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn texture(&self) -> Option<egui::TextureId> {
        self.shown.as_ref().and(self.texture)
    }

    pub fn shown_size(&self) -> Option<(u32, u32)> {
        self.shown.as_ref().map(|frame| (frame.size[0], frame.size[1]))
    }

    pub fn displayed_frame(&self) -> Option<&ViewportFrame> {
        self.shown.as_ref()
    }

    pub fn hide(&mut self) {
        self.shown = None;
        if let Some(texture) = self.texture.take() {
            self.display.renderer.write().free_texture(&texture);
        }
    }

    pub fn release(&mut self) {
        self.hide();
        self.viewport = None;
        self.declined = None;
        self.retry = None;
        self.memory_wait.clear();
        if self.pending.as_ref().is_some_and(|job| !matches!(job.result.try_recv(), Err(TryRecvError::Empty))) {
            self.pending = None;
        }
    }

    pub fn retry_due(&mut self, key: u64, ctx: &egui::Context, view: &materialcraft_engine::View3d, moving: bool) -> bool {
        retry_frame(&mut self.retry, key, ctx, view, moving)
    }

    /// Whether a view declined before the first VRAM reading arrived should draw on the device
    /// again; `reading` reports whether a reading is available now.
    pub fn memory_retry_due(
        &mut self,
        key: u64,
        ctx: &egui::Context,
        view: &materialcraft_engine::View3d,
        moving: bool,
        reading: impl FnOnce() -> bool,
    ) -> bool {
        // Another device frame reports back first and repaints when it does
        if self.pending.is_some() {
            return false;
        }

        if !GpuViewport::supports(&super::frame::frame_settings(view, 1, !moving)) {
            self.memory_wait.clear();
            return false;
        }

        match self.memory_wait.check(key, Instant::now(), reading) {
            MemoryCheck::Retry => {
                self.declined = None;
                true
            }
            MemoryCheck::Wait(after) => {
                ctx.request_repaint_after(after);
                false
            }
            MemoryCheck::Idle => false,
        }
    }

    pub fn can_draw(&self, key: u64, ctx: &egui::Context) -> bool {
        self.available() && (self.declined != Some(key) || deadline_reached(self.retry, key, ctx))
    }

    pub fn collect(app: &mut MaterialCraftApp, wanted: u64, moving_content: Option<u64>) {
        let Some(gpu) = &mut app.view3d.gpu else { return };
        let Some(pending) = gpu.pending.take() else { return };
        match pending.result.try_recv() {
            Ok(finished) => {
                gpu.viewport = Some(finished.viewport);
                let allowed = pending.key == wanted || !pending.full && moving_content == Some(pending.content);
                if allowed && gpu.available() && app.session.cook_resources.gpu_filters {
                    let frame = match finished.frame {
                        Ok(frame) => frame,
                        Err(error) => {
                            gpu.declined = Some(pending.key);
                            gpu.memory_wait.failed(pending.key, error, Instant::now());
                            gpu.retry = if matches!(error, RenderError::Timeout) && gpu.retry.is_none_or(|(key, _)| key != pending.key) {
                                const TIMEOUT_RETRY_DELAY: Duration = Duration::from_millis(500);
                                Some((pending.key, Instant::now() + TIMEOUT_RETRY_DELAY))
                            } else {
                                None
                            };
                            return;
                        }
                    };
                    gpu.retry = None;
                    gpu.declined = None;
                    let mut renderer = gpu.display.renderer.write();
                    if let Some(texture) = gpu.texture {
                        renderer.update_egui_texture_from_wgpu_texture(&gpu.display.device, &frame.view, wgpu::FilterMode::Linear, texture);
                    } else {
                        gpu.texture = Some(renderer.register_native_texture(&gpu.display.device, &frame.view, wgpu::FilterMode::Linear));
                    }
                    gpu.shown = Some(frame);
                    app.view3d.tex = None;
                    app.view3d.shown = None;
                    app.view3d.render_ms = finished.milliseconds;
                    app.view3d.renders += 1;
                    app.view3d.gpu_renders += 1;
                    app.view3d.shown_scene = Some(finished.scene);
                    app.view3d.key = Some((pending.key, pending.full));
                    if !pending.full {
                        app.view3d.move_level = super::frame::next_move_level(app.view3d.move_level, finished.milliseconds);
                    }
                    app.view3d.tex_size = Some(pending.area);
                }
            }
            Err(TryRecvError::Empty) => gpu.pending = Some(pending),
            Err(TryRecvError::Disconnected) => {
                gpu.declined = Some(pending.key);
                gpu.retry = None;
            }
        }
    }

    pub fn start(&mut self, ctx: &egui::Context, job: ViewportJob) -> bool {
        if self.pending.is_some() {
            return true;
        }

        let (sender, result) = mpsc::channel();
        let device = self.display.device.clone();
        let queue = self.display.queue.clone();
        let health = self.health.clone();
        let viewport = self.viewport.take();
        let (repaint, viewport_id) = (ctx.clone(), ctx.viewport_id());
        let (key, area, full, content) = (job.key, job.area, job.full, job.content);
        let worker = std::thread::Builder::new().name("materialcraft-view3d-gpu".into()).spawn(move || {
            let start = std::time::Instant::now();
            let mut viewport = viewport.unwrap_or_else(|| GpuViewport::new(&device, &queue, health));
            let maps = job.maps.each_ref().map(|m| match m {
                Some(NodeOutput::Device(image)) => Some(MaterialInput::Device(image)),
                Some(output) => output.ready_image().map(MaterialInput::Host),
                None => None,
            });
            let memory = || job.executor.as_ref().and_then(|executor| executor.preview_memory());
            let frame = viewport.render_with_memory(&job.scene.scene, maps, &job.light, &job.settings, job.pixels, memory);
            let milliseconds = start.elapsed().as_secs_f32() * 1_000.0;
            let _ = sender.send(Finished { viewport, frame, scene: job.scene, milliseconds });
            repaint.request_repaint_of(viewport_id);
        });
        if worker.is_err() {
            self.retry = None;
            return false;
        }

        self.pending = Some(Pending { key, full, area, content, result });
        true
    }
}

impl Drop for GpuView {
    fn drop(&mut self) {
        if let Some(texture) = self.texture.take() {
            self.display.renderer.write().free_texture(&texture);
        }
    }
}

#[test]
fn resting_ao_retires_a_timed_out_moving_frame_retry() {
    let view = materialcraft_engine::View3d { ambient_occlusion: 1, shadows: false, ..Default::default() };
    let ctx = egui::Context::default();
    let mut retry = Some((1, Instant::now()));
    assert!(retry_frame(&mut retry, 1, &ctx, &view, true));
    assert!(!retry_frame(&mut retry, 1, &ctx, &view, false));
    assert!(retry.is_none());
}
