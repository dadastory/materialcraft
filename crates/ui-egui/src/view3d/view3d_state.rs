use std::sync::Arc;

use egui::TextureHandle;
use materialcraft_render::{Lighting, Scene};

use super::frame_job::FrameJob;
use super::frame_scene::FrameScene;
use super::overlay::Overlay;
use super::relief_job::ReliefJob;
use super::{Subject, Tool};

pub(super) type FramePixels = (u32, u32, Arc<Vec<u8>>);

/// What the 3D view keeps between frames
#[derive(Default)]
pub struct View3dState {
    pub(crate) viewport: Option<egui::Rect>,
    pub(super) scene: Option<(String, Arc<Scene>)>,
    /// The scene displaced by the height output, keyed by what it was built from
    pub(super) displaced: Option<(u64, Arc<Scene>)>,
    /// The displaced scene building on a worker thread
    pub(super) relief_job: Option<ReliefJob>,
    pub(super) light: Option<Arc<Lighting>>,
    pub(super) tex: Option<TextureHandle>,
    /// What the texture shows: (content key, full quality)
    pub(super) key: Option<(u64, bool)>,
    /// The view size (points) the texture was rendered for
    pub(super) tex_size: Option<(u32, u32)>,
    /// The view size on the last frame
    pub(super) size: Option<(u32, u32)>,
    /// When the view's size or the camera last changed (app seconds)
    pub(super) changed_at: Option<f64>,
    /// The full-quality frame rendering on a worker thread
    pub(super) job: Option<FrameJob>,
    pub render_ms: f32,
    pub(super) map_error: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) gpu: Option<super::gpu_view::GpuView>,
    pub gpu_renders: u64,
    /// Frames rendered so far (previews and full quality)
    pub renders: u64,
    /// The last frame shown (RGBA8, for `view.screenshot`)
    pub shown: Option<(u32, u32, Arc<Vec<u8>>)>,
    /// The scene and camera that produced the displayed pixels
    pub(super) shown_scene: Option<FrameScene>,
    /// Index of the quality level of the last moving frame
    pub(super) move_level: usize,
    pub tool: Tool,
    /// What the Properties panel shows of the 3D view, with what else was inspected when it was
    /// chosen: picking a node or a graph afterwards takes the panel back
    pub(super) inspected: Option<(Subject, u64)>,
    /// The scene browser is open beside the view
    pub scene_browser: bool,
    /// The display buttons of the tool strip are folded away
    pub display_tools_hidden: bool,
    /// The mesh is selected
    pub selected: bool,
    /// The lines drawn over the frame, with the key of what they were made for
    pub(super) overlay: Option<(u64, Arc<Overlay>)>,
    /// The 3D tool's running press (b2-8: gesture state lives in app state)
    pub(super) press: super::navigation::Press,
}

impl View3dState {
    /// A frame or its displaced geometry is still being built in the background
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.relief_job.is_some() || self.gpu_busy()
    }

    fn gpu_busy(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.gpu.as_ref().is_some_and(super::gpu_view::GpuView::busy);
        #[cfg(target_arch = "wasm32")]
        false
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn attach_gpu(&mut self, display: &eframe::egui_wgpu::RenderState) -> Option<materialcraft_render::DeviceHealth> {
        self.gpu = super::gpu_view::GpuView::new(display);
        self.gpu.as_ref().map(|gpu| gpu.health.clone())
    }

    pub(crate) fn gpu_available(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.gpu.as_ref().is_some_and(super::gpu_view::GpuView::available);
        #[cfg(target_arch = "wasm32")]
        false
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn release_gpu(&mut self) {
        if let Some(gpu) = &mut self.gpu {
            if gpu.texture().is_some() {
                self.key = None;
                self.shown_scene = None;
                self.tex_size = None;
            }
            gpu.release();
        }
    }

    pub(crate) fn backend(&self) -> &'static str {
        #[cfg(not(target_arch = "wasm32"))]
        if self.gpu.as_ref().and_then(super::gpu_view::GpuView::shown_size).is_some() {
            return "gpu";
        }

        if self.shown.is_some() { "cpu" } else { "none" }
    }

    pub(super) fn texture(&self) -> Option<egui::TextureId> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(texture) = self.gpu.as_ref().and_then(super::gpu_view::GpuView::texture) {
            return Some(texture);
        }

        self.tex.as_ref().map(egui::TextureHandle::id)
    }

    pub(super) fn shown_size(&self) -> Option<(u32, u32)> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(size) = self.gpu.as_ref().and_then(super::gpu_view::GpuView::shown_size) {
            return Some(size);
        }

        self.shown.as_ref().map(|(width, height, _)| (*width, *height))
    }

    pub(crate) fn read_frame(&self) -> Result<Option<FramePixels>, &'static str> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(frame) = self.gpu.as_ref().and_then(super::gpu_view::GpuView::displayed_frame) {
            return super::output::read_gpu(frame).map(Some);
        }

        Ok(self.shown.clone())
    }
}
