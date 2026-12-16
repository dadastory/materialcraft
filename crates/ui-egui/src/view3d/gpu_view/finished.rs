use materialcraft_render::gpu_viewport::{GpuViewport, RenderError, ViewportFrame};

use crate::view3d::frame_scene::FrameScene;

pub(super) struct Finished {
    pub(super) viewport: GpuViewport,
    pub(super) frame: Result<ViewportFrame, RenderError>,
    pub(super) scene: FrameScene,
    pub(super) milliseconds: f32,
}
