use std::sync::mpsc::Receiver;

use super::finished::Finished;

pub(super) struct Pending {
    pub(super) key: u64,
    pub(super) full: bool,
    pub(super) area: (u32, u32),
    pub(super) content: u64,
    pub(super) result: Receiver<Finished>,
}
