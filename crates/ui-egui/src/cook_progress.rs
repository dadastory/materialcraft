//! Pictures completed in the active editor cook. The session publishes the coherent material at the end.
use materialcraft_engine::{core::NodeId, eval::NodeResult};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::Receiver,
    },
};

mod held_pictures;
pub(crate) use held_pictures::HeldPictures;

pub(crate) struct CookProgress {
    pub document: u64,
    pub graph: usize,
    pub size: [u32; 2],
    pub total: usize,
    pub completed: Arc<AtomicUsize>,
    pub gpu_operations: Arc<AtomicUsize>,
    pub repaint_pending: Arc<AtomicBool>,
    pub pictures: HashMap<NodeId, NodeResult>,
    pub screen: Option<(NodeId, NodeResult)>,
    pub screen_rx: Receiver<(NodeId, NodeResult)>,
    pub incoming: Receiver<(NodeId, NodeResult)>,
}

impl CookProgress {
    pub fn collect(&mut self) {
        self.repaint_pending.store(false, Ordering::Release);
        self.pictures.extend(self.incoming.try_iter());
        if let Ok(screen) = self.screen_rx.try_recv() {
            self.screen = Some(screen);
        }
        if self.screen.as_ref().is_some_and(|(id, _)| self.pictures.contains_key(id)) {
            self.screen = None;
        }
    }

    pub fn count(&self) -> usize {
        self.completed.load(Ordering::Relaxed)
    }
}
