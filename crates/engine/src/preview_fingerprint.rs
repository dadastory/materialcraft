//! Stable keys for disposable library thumbnails, independent of process addresses and timestamps.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use materialcraft_core::Package;
use sha2::{Digest, Sha256};

use crate::NodeLibrary;

mod revision;
use revision::Revision;

const RESOURCE_HASH_CHUNK_BYTES: usize = 64 * 1024;

/// Only assets requested by a thumbnail store need a process-local texture revision.
#[derive(Debug, Default)]
pub(crate) struct PreviewRevisions(Mutex<BTreeMap<String, BTreeMap<String, Revision>>>);

impl NodeLibrary {
    /// An immutable library keeps its texture revisions across ordinary document edits and switches.
    pub fn preview_revision(&self, package: &str, graph: &str) -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mut seen = self.preview_revisions.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&revision) = seen.get(package).and_then(|graphs| graphs.get(graph)) {
            return revision.id;
        }
        if self.packages.get(package).and_then(|source| source.graph_by_name(graph)).is_none() {
            return 0;
        }
        let revision = NEXT.fetch_add(1, Ordering::Relaxed);
        seen.entry(package.to_owned()).or_default().insert(graph.to_owned(), Revision { id: revision, fingerprint: None });
        revision
    }

    /// On a real library replacement, carry over the displayed revisions whose inputs still agree.
    pub(crate) fn reuse_preview_revisions(&self, previous: &Self) {
        if std::ptr::eq(self, previous) {
            return;
        }
        let mut requested = previous.preview_revisions.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if requested.is_empty() {
            return;
        }
        let all_shared = self.packages.len() == previous.packages.len()
            && self.packages.iter().all(|(path, p)| previous.packages.get(path).is_some_and(|old| std::sync::Arc::ptr_eq(p, old)));
        let cancel = AtomicBool::new(false);
        if !all_shared {
            requested.retain(|package, graphs| {
                if !self.preview_sources_shared(previous, package) {
                    graphs.retain(|graph, revision| {
                        let current = || self.compute_fingerprint(package, graph, &cancel);
                        let old = || revision.fingerprint.or_else(|| previous.compute_fingerprint(package, graph, &cancel));
                        #[cfg(not(target_arch = "wasm32"))]
                        let (new, prior) = rayon::join(current, old);
                        #[cfg(target_arch = "wasm32")]
                        let (new, prior) = (current(), old());
                        revision.fingerprint = new;
                        new.is_some() && new == prior
                    });
                }
                !graphs.is_empty()
            });
        }
        let mut seen = self.preview_revisions.0.lock().unwrap_or_else(PoisonError::into_inner);
        for (package, graphs) in requested {
            let current = seen.entry(package).or_default();
            for (graph, revision) in graphs {
                current.entry(graph).or_insert(revision);
            }
        }
    }

    // Reload preserves a package Arc only after verifying the document and every sidecar.
    // A changed dependency still needs the per-graph content check, including layout-only edits.
    fn preview_sources_shared<'a>(&'a self, previous: &Self, root: &'a str) -> bool {
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        while let Some(path) = pending.pop() {
            if !visited.insert(path) {
                continue;
            }
            let Some(source) = self.packages.get(path) else { return false };
            if !previous.packages.get(path).is_some_and(|old| std::sync::Arc::ptr_eq(source, old)) {
                return false;
            }
            pending.extend(source.graphs.iter().flat_map(|graph| graph.instances()).map(|instance| instance.package.as_str()).filter(|path| !path.is_empty()));
        }
        true
    }

    /// Hash the reachable preview graphs and referenced bitmap bytes. The disk store also keys
    /// the renderer and size. A dynamic resource or an incomplete material uses the wider source key.
    pub fn preview_fingerprint(&self, package: &str, graph: &str, cancel: &AtomicBool) -> Option<[u8; 32]> {
        let key = self.compute_fingerprint(package, graph, cancel)?;

        // Keep the thumbnail worker's digest so reload only hashes the new revision
        if let Some(entry) = self.preview_revisions.0.lock().unwrap_or_else(PoisonError::into_inner).get_mut(package).and_then(|graphs| graphs.get_mut(graph)) {
            entry.fingerprint = Some(key);
        }
        Some(key)
    }

    fn compute_fingerprint(&self, package: &str, graph: &str, cancel: &AtomicBool) -> Option<[u8; 32]> {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let source = self.packages.get(package)?;
        let (index, _) = source.graph_by_name(graph)?;
        if let Ok(mut snapshot) = materialcraft_formats::material::snapshot_with_registry(source, index, &self.packages)
            && !snapshot.graphs.iter().flat_map(|g| &g.nodes).any(|node| {
                let key = if node.def == "text" { "fontdata" } else { "resource" };
                node.bindings.contains_key(key) || node.functions.contains_key(key) || node.input_values.contains_key(key)
            })
        {
            let mut hash = Sha256::new();
            serde_json::to_writer(&mut hash, &("materialcraft-library-preview-v2", package, graph, &snapshot.format_version)).ok()?;
            for source_graph in &mut snapshot.graphs {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                clear_embedded_layout(source_graph);
                source_graph.attributes = Default::default();
                source_graph.presets.clear();
                materialcraft_eval::write_graph_cook_content(source_graph, &mut hash).ok()?;
            }
            hash_resources(&snapshot, &mut hash, cancel)?;
            return Some(hash.finalize().into());
        }
        self.package_preview_fingerprint(package, graph, cancel)
    }

    fn package_preview_fingerprint(&self, package: &str, graph: &str, cancel: &AtomicBool) -> Option<[u8; 32]> {
        let mut hash = Sha256::new();
        serde_json::to_writer(&mut hash, &("materialcraft-library-preview-v1", package, graph)).ok()?;
        let mut pending = BTreeSet::from([package]);
        let mut visited = BTreeSet::new();
        while let Some(path) = pending.pop_first() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }

            if !visited.insert(path) {
                continue;
            }

            let source = self.packages.get(path)?;

            // Stream the model to include bytes omitted from package serialization without a copy
            serde_json::to_writer(&mut hash, &(path, source.as_ref())).ok()?;
            hash_resources(source, &mut hash, cancel)?;

            for instance in source.graphs.iter().flat_map(|graph| graph.instances()) {
                if !instance.package.is_empty() && !visited.contains(instance.package.as_str()) {
                    pending.insert(&instance.package);
                }
            }
        }

        Some(hash.finalize().into())
    }
}

// Embedded canvases serialize their positions and annotations inside parameter values.
fn clear_embedded_layout(graph: &mut materialcraft_core::Graph) {
    for function in graph.functions_mut() {
        function.annotations = Default::default();
        for node in &mut function.nodes {
            node.pos = [0.0; 2];
        }
    }
    for value in graph.nodes.iter_mut().flat_map(|node| node.params.values_mut()) {
        if let materialcraft_core::Value::PatternGraph(pattern) = value {
            pattern.annotations = Default::default();
            for node in &mut pattern.nodes {
                node.position = [0.0; 2];
            }
        }
    }
}

fn hash_resources(source: &Package, hash: &mut Sha256, cancel: &AtomicBool) -> Option<()> {
    for resource in &source.resources {
        serde_json::to_writer(&mut *hash, resource).ok()?;
        hash.update((resource.bytes.len() as u64).to_le_bytes());
        for chunk in resource.bytes.as_slice().chunks(RESOURCE_HASH_CHUNK_BYTES) {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            hash.update(chunk);
        }
    }
    Some(())
}

#[cfg(test)]
#[path = "preview_fingerprint.test.rs"]
mod tests;
