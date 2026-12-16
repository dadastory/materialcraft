use crate::snapshot::Snapshot;
use materialcraft_core::Package;

/// Snapshot stacks and gesture boundaries shared by active and inactive documents
#[derive(Default)]
pub(crate) struct DocumentHistory {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    merge_key: Option<String>,
}

impl DocumentHistory {
    pub(crate) fn record(&mut self, snapshot: Snapshot, key: Option<&str>, limit: usize) {
        // Retain the state before a gesture, while each edit still has its own rollback snapshot
        if key.is_none() || self.merge_key.as_deref() != key || self.undo.is_empty() {
            self.undo.push(snapshot);
        }

        self.redo.clear();
        self.trim(limit);
        self.merge_key = key.map(str::to_owned);
    }

    pub(crate) fn trim(&mut self, limit: usize) {
        // Both stacks pop from the end, so discard their most distant states first
        self.undo.drain(..self.undo.len().saturating_sub(limit));
        self.redo.drain(..self.redo.len().saturating_sub(limit));
    }

    pub(crate) fn finish_edit(&mut self) {
        self.merge_key = None;
    }

    /// Takes back the gesture still open (merged edits since the last [`Self::finish_edit`]): the state before it,
    /// leaving no undo or redo step. `None` when no gesture is open.
    pub(crate) fn cancel(&mut self) -> Option<Snapshot> {
        self.merge_key.take()?;
        self.undo.pop()
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The package of the newest recorded state that was unmodified: a save point the redo stack holds (an undo past a
    /// save), else the one the undo stack holds (the state the first edit after an open or a save started from).
    pub(crate) fn unmodified(&self) -> Option<&Package> {
        self.redo.iter().rev().chain(self.undo.iter().rev()).find(|snapshot| !snapshot.modified).map(|snapshot| &snapshot.pkg)
    }

    pub(crate) fn labels(&self) -> Vec<String> {
        self.undo.iter().map(|snapshot| snapshot.label.clone()).collect()
    }

    pub(crate) fn undo(&mut self, mut current: Snapshot, limit: usize) -> Option<Snapshot> {
        let snapshot = self.undo.pop()?;
        current.label.clone_from(&snapshot.label);
        self.redo.push(current);
        self.trim(limit);
        self.finish_edit();
        Some(snapshot)
    }

    pub(crate) fn redo(&mut self, mut current: Snapshot, limit: usize) -> Option<Snapshot> {
        let snapshot = self.redo.pop()?;
        current.label.clone_from(&snapshot.label);
        self.undo.push(current);
        self.trim(limit);
        self.finish_edit();
        Some(snapshot)
    }

    pub(crate) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.finish_edit();
    }
}
