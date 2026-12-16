/// A graph resource dragged from an open Explorer package
#[derive(Clone)]
pub(crate) struct GraphDragPayload {
    pub document: u64,
    pub name: String,
}
