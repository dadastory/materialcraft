#[derive(Clone, Copy, Debug)]
pub(super) struct Revision {
    pub(super) id: u64,
    pub(super) fingerprint: Option<[u8; 32]>,
}
