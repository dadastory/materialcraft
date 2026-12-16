#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, OnceLock};

use craft_host::queue::Cancel;
use craft_ui::primitives::{LoadFailure, LoadedPicture, Revision, ThumbRender, ThumbRequest, ThumbSource};
use craft_ui::shell::ThumbKey;
use egui::ColorImage;
use materialcraft_engine::core::Graph;
use materialcraft_render::{Lighting, Maps, Scene, Settings};

#[cfg(not(target_arch = "wasm32"))]
use super::{preview_cache_settings::PreviewCacheSettings, preview_disk_cache::PreviewDiskCache};

const TEMPLATE_COOK_LOG2_SIDE: u32 = 8;
const STUDIO_CAMERA_DISTANCE_IN_RADII: f32 = 2.7;
const STUDIO_SAMPLES_PER_AXIS: u32 = 2;

// Built-in templates never change within a run
pub(super) const TEMPLATE_REVISION: Revision = Revision::new(0);

/// One draw of the material cards on Home or New Graph.
#[derive(Clone, Default)]
pub(crate) struct TemplatePreview {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) studio: Arc<OnceLock<(Lighting, Scene)>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) persistence: Option<PreviewCacheSettings>,
}

impl ThumbSource<ThumbKey> for TemplatePreview {
    fn revision(&self, _key: &ThumbKey, _request: &ThumbRequest) -> Revision {
        TEMPLATE_REVISION
    }

    fn render(&self, key: &ThumbKey, request: &ThumbRequest) -> ThumbRender {
        match key {
            ThumbKey::Template(id) if id != crate::template_card::FUNCTION_TEMPLATE => {
                let (id, side) = (id.clone(), request.side);
                let source = self.clone();
                ThumbRender::Later(Box::new(move |cancel| source.picture(&id, side, cancel)))
            }
            _ => ThumbRender::Blank,
        }
    }
}

impl TemplatePreview {
    fn picture(&self, id: &str, side: u32, cancel: &Cancel) -> Result<LoadedPicture, LoadFailure> {
        if cancel.is_cancelled() {
            return Err(LoadFailure::Missing);
        }

        let graph = materialcraft_engine::samples::template(id, "t", TEMPLATE_COOK_LOG2_SIDE).map_err(|_| LoadFailure::Missing)?;

        #[cfg(not(target_arch = "wasm32"))]
        let rgba = {
            let disk = self.persistence.clone().and_then(PreviewDiskCache::configured);
            template_pixels(disk, graph, side, cancel, |graph| self.render_template(graph, side, cancel))
        };
        #[cfg(target_arch = "wasm32")]
        let rgba = self.render_template(graph, side, cancel);

        let rgba = rgba.ok_or(LoadFailure::Missing)?;
        Ok(LoadedPicture::Image(ColorImage::from_rgba_unmultiplied([side as usize; 2], &rgba)))
    }

    fn render_template(&self, graph: Graph, side: u32, cancel: &Cancel) -> Option<Vec<u8>> {
        if cancel.is_cancelled() {
            return None;
        }

        // Only the first disk miss builds the studio, which drops with the last job
        let studio = || (Lighting::new("studio"), Scene::builtin("sphere"));
        #[cfg(not(target_arch = "wasm32"))]
        let (light, scene) = self.studio.get_or_init(studio);

        // A hidden browser window can leave inline jobs queued until the next visit
        #[cfg(target_arch = "wasm32")]
        let (light, scene) = &studio();

        if cancel.is_cancelled() {
            return None;
        }

        let settings = Settings { distance: STUDIO_CAMERA_DISTANCE_IN_RADII, supersample: STUDIO_SAMPLES_PER_AXIS, ..Default::default() };
        let mut session = materialcraft_engine::Session::new(materialcraft_engine::core::Package::new("t"));
        session.pkg.graphs.push(graph);
        session.material_preview = materialcraft_engine::MaterialPreview::for_graph(&session.pkg, 0);

        session.cook();
        let maps = Maps::from_usages(session.material_maps());
        materialcraft_render::render_cancellable(scene, &maps, light, &settings, side, side, cancel.flag())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn template_pixels(disk: Option<PreviewDiskCache>, graph: Graph, side: u32, cancel: &Cancel, render: impl FnOnce(Graph) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    use sha2::{Digest, Sha256};

    if let Some(disk) = disk.filter(PreviewDiskCache::enabled) {
        let mut hash = Sha256::new();

        // Built-in graphs are self-contained and use a separate key space from flat library tiles
        hash.update(b"materialcraft-template-studio-sphere-v1");
        if materialcraft_engine::eval::write_graph_cook_content(&graph, &mut hash).is_ok() {
            return disk.get_or_render(hash.finalize().into(), side, cancel, || render(graph));
        }
    }

    render(graph)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "template_preview.test.rs"]
mod tests;
