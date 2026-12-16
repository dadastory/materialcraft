use crate::{
    Session, cmd,
    commands::{CommandSpec, always, bad},
};
use materialcraft_nodes::atomic::BlurExecutor;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, PoisonError};

/// Session preferences for rebuildable node outputs and native filter execution.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CookResources {
    pub cache_mib: u32,
    pub gpu_filters: bool,
}

impl Default for CookResources {
    fn default() -> Self {
        Self { cache_mib: materialcraft_eval::Cache::DEFAULT_MIB, gpu_filters: true }
    }
}

impl CookResources {
    // Representable in bytes on the 32-bit browser as well as on desktop.
    pub const MAX_CACHE_MIB: u32 = 2048;
}

pub(crate) type BlurFactory = Arc<dyn Fn() -> Option<Arc<dyn BlurExecutor>> + Send + Sync>;

impl Session {
    /// A caller supplies its lazy compute factory. A bare engine session is CPU-only.
    pub fn install_blur_factory(&mut self, factory: impl Fn() -> Option<Arc<dyn BlurExecutor>> + Send + Sync + 'static) {
        // Switch to the presentation device once it becomes available
        self.blur_factory = Some(Arc::new(factory));
        self.blur_executor = None;
        self.acquire_cook_executor();
    }

    pub(crate) fn acquire_cook_executor(&mut self) {
        if self.document_open && self.cook_resources.gpu_filters && self.blur_executor.is_none() {
            self.blur_executor = self.blur_factory.as_ref().and_then(|factory| factory());
        }
    }

    /// End the workspace's cook history. A finishing worker keeps its own result and cannot refill the next workspace.
    pub(crate) fn release_cook_resources(&mut self) {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner).set_limit(0);
        self.cache = Arc::new(Mutex::new(materialcraft_eval::Cache::new((self.cook_resources.cache_mib as usize) << 20)));
        *self.inspection_means.get_mut().unwrap_or_else(PoisonError::into_inner) = Default::default();
        self.blur_executor = None;
    }
}

pub(crate) fn command() -> CommandSpec {
    cmd!(
        "session.resources",
        "Cook resource settings",
        [],
        None,
        "{cacheMib?: 0..2048, gpuFilters?: bool} sets cook history and GPU filter permission. Returns settings, retainedBytes and entries.",
        always,
        configure
    )
}

fn configure(session: &mut Session, values: &Value) -> crate::Result<Value> {
    let mut prefs = session.cook_resources;
    if let Some(value) = values.get("cacheMib") {
        prefs.cache_mib = value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n <= CookResources::MAX_CACHE_MIB)
            .ok_or_else(|| bad("session.resources", format!("cacheMib must be an integer from 0 to {}", CookResources::MAX_CACHE_MIB)))?;
    }
    if let Some(value) = values.get("gpuFilters") {
        prefs.gpu_filters = value.as_bool().ok_or_else(|| bad("session.resources", "gpuFilters must be a boolean"))?;
    }
    let backend_changed = prefs.gpu_filters != session.cook_resources.gpu_filters;
    let cache_changed = prefs.cache_mib != session.cook_resources.cache_mib;
    session.cook_resources = prefs;
    if backend_changed {
        // Release active planes and cancel obsolete work with the old executor
        session.cooked = Default::default();
        session.cooked_graph = None;
        session.material_cooked.clear();
        session.release_cook_resources();
        session.acquire_cook_executor();
        session.dirty = true;
        session.cook_epoch = session.cook_epoch.wrapping_add(1);
    } else if cache_changed {
        session.cache.lock().unwrap_or_else(PoisonError::into_inner).set_limit((prefs.cache_mib as usize) << 20);
    }
    let cache = session.cache.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(json!({"cacheMib": prefs.cache_mib, "gpuFilters": prefs.gpu_filters, "retainedBytes": cache.bytes(), "entries": cache.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_last_document_detaches_in_flight_cooks_and_keeps_the_budget() {
        let mut session = crate::sample_session();
        session.graph_mut().unwrap().size = [5; 2];
        crate::execute(&mut session, "session.resources", &json!({"cacheMib": 8, "gpuFilters": false})).unwrap();
        session.cook();
        let package = session.pkg.clone();
        let worker_cache = session.cache.clone();
        assert!(worker_cache.lock().unwrap().bytes() > 0);
        let plane = Arc::downgrade(session.cooked.nodes.values().find_map(|node| node.outputs.first()?.as_image()).unwrap().shared_data());

        crate::execute(&mut session, "package.close", &json!({"discard": true})).unwrap();
        assert!(plane.upgrade().is_none());
        let mut options = materialcraft_eval::Options::new(&|_| None);
        options.max_size = Some(32);
        let finished = materialcraft_eval::cook(&package, 0, &options, &worker_cache);
        assert!(finished.nodes.values().all(|node| node.error.is_none()));
        let resources = crate::execute(&mut session, "session.resources", &json!({})).unwrap();
        assert_eq!(resources, json!({"cacheMib": 8, "gpuFilters": false, "retainedBytes": 0, "entries": 0}));
        session.open_package(package, None).unwrap();
        session.cook();
        assert!(session.cache.lock().unwrap().bytes() > 0);
    }

    #[test]
    fn the_last_close_releases_the_executor_until_another_package_opens() {
        use crate::image::Image;
        use materialcraft_core::OutputFormat;
        use materialcraft_nodes::atomic::{BlurAxis, BlurExecution};
        struct Device;
        impl BlurExecutor for Device {
            fn execute(&self, _: &Image, _: &[BlurAxis], _: OutputFormat, _: Option<&std::sync::atomic::AtomicBool>) -> Option<(Image, BlurExecution)> {
                None
            }
        }
        let mut session = crate::sample_session();
        session.install_blur_factory(|| Some(Arc::new(Device)));
        let initial = Arc::downgrade(session.blur_executor.as_ref().unwrap());
        session.install_blur_factory(|| Some(Arc::new(Device)));
        assert!(initial.upgrade().is_none(), "installing the presentation factory must retire the headless executor");
        let device = Arc::downgrade(session.blur_executor.as_ref().unwrap());
        let package = session.pkg.clone();
        crate::execute(&mut session, "package.close", &json!({"discard": true})).unwrap();
        assert!(device.upgrade().is_none());
        for enabled in [false, true] {
            crate::execute(&mut session, "session.resources", &json!({"gpuFilters": enabled})).unwrap();
            assert!(session.blur_executor.is_none());
        }
        session.open_package(package, None).unwrap();
        assert!(session.blur_executor.is_some());
    }

    #[test]
    fn invalid_resource_updates_leave_a_warm_session_intact() {
        let mut session = crate::sample_session();
        session.graph_mut().unwrap().size = [5; 2];
        session.cook();
        let read = |session: &mut Session| crate::execute(session, "session.resources", &json!({})).unwrap();
        let warm = read(&mut session);
        assert!(warm["retainedBytes"].as_u64().unwrap() > 0);
        for bad in [json!({"cacheMib": 0, "gpuFilters": "off"}), json!({"cacheMib": -1}), json!({"cacheMib": CookResources::MAX_CACHE_MIB + 1})] {
            assert!(crate::execute(&mut session, "session.resources", &bad).is_err());
            assert_eq!(read(&mut session), warm);
        }
        let history = session.history();
        let modified = session.modified;
        let disabled = crate::execute(&mut session, "session.resources", &json!({"cacheMib": 0})).unwrap();
        assert_eq!(disabled["entries"], 0);
        assert_eq!(disabled["retainedBytes"], 0);
        assert_eq!(session.history(), history);
        assert_eq!(session.modified, modified);

        // Apply both limits to the replacement cache, including zero
        for (gpu, limit) in [(false, 16), (true, 0)] {
            crate::execute(&mut session, "session.resources", &json!({"cacheMib": limit, "gpuFilters": gpu})).unwrap();
            session.cook();
            let state = read(&mut session);
            assert_eq!(state["gpuFilters"], gpu);
            assert_eq!(state["retainedBytes"].as_u64().unwrap() > 0, limit > 0);
        }
    }
}
