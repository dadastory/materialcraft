use super::NodeLibrary;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(super) struct SharedLibrary {
    current: Mutex<Option<Arc<NodeLibrary>>>,
    loading: Mutex<()>,
}

impl SharedLibrary {
    fn current(&self) -> Option<Arc<NodeLibrary>> {
        self.current.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    pub(super) fn get(&self, reload: bool, load: impl FnOnce(Option<&NodeLibrary>) -> NodeLibrary) -> Arc<NodeLibrary> {
        if !reload && let Some(current) = self.current() {
            return current;
        }

        // Readers keep the preceding snapshot while a writer loads its replacement
        let _loading = self.loading.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = self.current();
        if !reload && let Some(current) = previous {
            return current;
        }

        let library = Arc::new(load(previous.as_deref()));
        *self.current.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(library.clone());
        library
    }
}

#[cfg(test)]
mod reload_tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn readers_keep_the_previous_library_while_a_reload_is_loading() {
        let shared = SharedLibrary::default();
        let first = shared.get(false, |_| NodeLibrary::default());

        std::thread::scope(|scope| {
            let (started, ready) = mpsc::sync_channel(0);
            let (release, released) = mpsc::sync_channel(0);
            let reload = scope.spawn(|| {
                shared.get(true, move |_| {
                    started.send(()).unwrap();
                    released.recv().unwrap();
                    NodeLibrary::default()
                })
            });
            ready.recv().unwrap();

            let (read, result) = mpsc::channel();
            let reader = &shared;
            scope.spawn(move || read.send(reader.get(false, |_| panic!("unexpected cold load"))));
            let snapshot = result.recv_timeout(Duration::from_secs(5));
            release.send(()).unwrap();
            let latest = reload.join().unwrap();

            assert!(Arc::ptr_eq(&first, &snapshot.unwrap()));
            assert!(Arc::ptr_eq(&latest, &shared.current().unwrap()));
        });
    }
}
