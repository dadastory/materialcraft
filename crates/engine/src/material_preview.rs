use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, PoisonError, Weak};

use craft_texture::Image;
use materialcraft_core::{GraphData, MaterialChannel, Package};
use materialcraft_eval::NodeOutput;
use serde::{Deserialize, Serialize};

use crate::{MaterialSource, Session};

/// Automatic graph outputs with explicit channel overrides
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterialPreview {
    pub graph: Option<usize>,
    pub channels: BTreeMap<MaterialChannel, MaterialSource>,
}

struct Binding {
    channel: MaterialChannel,
    source: MaterialSource,
    port: Option<usize>,
}

/// Only the graph topology and assignments determine ports. Images and their cook keys are read live.
pub(crate) struct MaterialBindings {
    preview: MaterialPreview,
    graphs: Vec<Weak<GraphData>>,
    bindings: Arc<[Binding]>,
}

impl MaterialPreview {
    pub fn for_graph(package: &Package, graph: usize) -> Self {
        Self { graph: package.graphs.get(graph).filter(|graph| graph.function.is_none()).map(|_| graph), channels: BTreeMap::new() }
    }

    pub fn sources(&self, package: &Package) -> BTreeMap<MaterialChannel, MaterialSource> {
        let mut sources = BTreeMap::new();
        if let Some(index) = self.graph
            && let Some(graph) = package.graphs.get(index)
        {
            for node in graph.nodes.iter().filter(|node| node.def == "output") {
                let source = MaterialSource { graph: index, node: node.id, port: "output".into() };
                if let Some(channel) = MaterialChannel::from_id(materialcraft_eval::output_usage(node))
                    && source.is_image(package)
                {
                    sources.entry(channel).or_insert(source);
                }
            }
        }
        sources.extend(self.channels.clone());
        sources
    }

    pub fn graphs(&self) -> BTreeSet<usize> {
        self.graph.into_iter().chain(self.channels.values().map(|source| source.graph)).collect()
    }

    pub(crate) fn remove_graph(&mut self, graph: usize) {
        self.graph = self.graph.filter(|index| *index != graph).map(|index| if index > graph { index - 1 } else { index });
        self.channels.retain(|_, source| source.graph != graph);
        for source in self.channels.values_mut() {
            if source.graph > graph {
                source.graph -= 1;
            }
        }
    }
}

/// Scene units across a built-in mesh: a meter
const MESH_SIZE: f32 = 100.0;

impl Session {
    fn material_bindings(&self) -> Arc<[Binding]> {
        let mut held = self.material_bindings.lock().unwrap_or_else(PoisonError::into_inner);
        let graphs = &self.pkg.graphs;
        if let Some(old) = held.as_ref()
            && old.preview == self.material_preview
            && old.graphs.len() == graphs.len()
            && old.graphs.iter().zip(graphs).all(|(snapshot, graph)| std::ptr::eq(snapshot.as_ptr(), &**graph))
        {
            return Arc::clone(&old.bindings);
        }
        let bindings: Arc<[_]> = self
            .material_preview
            .sources(&self.pkg)
            .into_iter()
            .map(|(channel, source)| {
                let port = source.port_index(&self.pkg);
                Binding { channel, source, port }
            })
            .collect();
        *held = Some(MaterialBindings {
            preview: self.material_preview.clone(),
            graphs: graphs.iter().map(|graph| graph.weak_snapshot()).collect(),
            bindings: Arc::clone(&bindings),
        });
        bindings
    }

    /// The 3D view as it renders. With `physical_size` on, the material is sized by the physical
    /// size of the graph it comes from: a graph a meter wide covers the mesh once, one half a
    /// meter wide twice
    pub fn rendered_view3d(&self) -> crate::View3d {
        let mut view = self.view3d.clone();
        if !view.physical_size {
            return view;
        }

        let graph = self.material_preview.graph.or_else(|| self.material_preview.channels.values().next().map(|source| source.graph));
        let Some([width, height, _]) = graph.and_then(|index| self.pkg.graphs.get(index)).map(|graph| graph.physical_size) else { return view };

        // A graph without a physical size leaves the material as it is
        let (lowest, highest) = (*crate::View3d::REPEATS.start(), *crate::View3d::REPEATS.end());
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            view.uv_scale = [(view.uv_scale[0] * MESH_SIZE / width).clamp(lowest, highest), (view.uv_scale[1] * MESH_SIZE / height).clamp(lowest, highest)];
        }
        view
    }

    /// Show a material graph on open, retaining the material while editing functions
    pub(crate) fn open_material_preview(&mut self) {
        if self.view_outputs_on_open && self.graph().is_ok_and(|graph| graph.function.is_none()) {
            self.material_preview = MaterialPreview::for_graph(&self.pkg, self.graph);
        }
        self.select_cooked_graph();
    }

    /// Node identifiers are local to a graph. Only a preview published for this graph can fill its editor.
    pub(crate) fn select_cooked_graph(&mut self) {
        if self.cooked_graph == Some(self.graph) {
            return;
        }
        let selected = self.material_cooked.remove(&self.graph);
        let keep = self.material_preview.graphs();
        self.material_cooked.retain(|graph, _| keep.contains(graph));
        let old = std::mem::take(&mut self.cooked);
        if let Some(graph) = self.cooked_graph.take().filter(|graph| keep.contains(graph)) {
            self.material_cooked.insert(graph, old);
        }
        if let Some(cooked) = selected {
            self.cooked = cooked;
            self.cooked_graph = Some(self.graph);
        }
    }

    pub(crate) fn clear_preview_results(&mut self) {
        self.cooked = Default::default();
        self.cooked_graph = None;
        self.material_cooked.clear();
    }

    pub fn material_image(&self, source: &MaterialSource) -> Option<&Image> {
        self.material_output(source)?.as_image()
    }

    fn material_output(&self, source: &MaterialSource) -> Option<&NodeOutput> {
        let port = source.port_index(&self.pkg)?;
        let cooked = self.preview_cooked(source.graph)?;
        cooked.nodes.get(&source.node)?.outputs.get(port)
    }

    fn preview_cooked(&self, graph: usize) -> Option<&materialcraft_eval::Cooked> {
        if self.cooked_graph == Some(graph) { Some(&self.cooked) } else { self.material_cooked.get(&graph) }
    }

    /// Assigned image channels, including sources outside the open graph
    pub fn material_maps(&self) -> Vec<(&'static str, &Image)> {
        self.material_bindings()
            .iter()
            .filter_map(|binding| {
                let cooked = self.preview_cooked(binding.source.graph)?;
                Some((binding.channel.id(), cooked.image(binding.source.node, binding.port?)?))
            })
            .collect()
    }

    /// Assigned image channels without downloading any device-backed pixels
    pub fn material_outputs(&self) -> Vec<(&'static str, &NodeOutput)> {
        self.material_bindings()
            .iter()
            .filter_map(|binding| {
                let cooked = self.preview_cooked(binding.source.graph)?;
                let output = cooked.nodes.get(&binding.source.node)?.outputs.get(binding.port?)?;
                output.image_info()?;
                Some((binding.channel.id(), output))
            })
            .collect()
    }

    /// A source's identity, selected port and cooked content
    pub fn material_source_key(&self, source: &MaterialSource) -> u64 {
        self.source_key_at(source, source.port_index(&self.pkg))
    }

    fn source_key_at(&self, source: &MaterialSource, port: Option<usize>) -> u64 {
        let result = self.preview_cooked(source.graph).and_then(|cooked| cooked.nodes.get(&source.node));
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (source, port, result.map(|result| result.key)).hash(&mut hash);
        hash.finish()
    }

    /// The current source and cook key for one assignment, as used for displacement.
    pub fn material_channel_key(&self, channel: MaterialChannel) -> Option<u64> {
        let bindings = self.material_bindings();
        let binding = bindings.iter().find(|binding| binding.channel == channel)?;
        Some(self.source_key_at(&binding.source, binding.port))
    }

    /// Assignment and cooked content both invalidate the rendered preview
    pub fn material_key(&self) -> u64 {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for binding in self.material_bindings().iter() {
            (binding.channel, self.source_key_at(&binding.source, binding.port)).hash(&mut hash);
        }
        hash.finish()
    }
}
