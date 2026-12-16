use crate::live::Live;
use crate::{BridgeClient, Headless};
use std::sync::{Arc, Mutex};

/// Where tools run
pub enum Backend {
    /// An in-process session
    Headless(Arc<Mutex<Headless>>),
    /// The running desktop app, over its control channel (`materialcraft --control`; deprecated)
    Bridge(Arc<BridgeClient>),
    /// The open window while agents may use it, otherwise a headless session ([`crate::live`])
    Live(Arc<Live>),
}
