//! Single texels of a resident image, read on a worker so the 2D view never waits for the device and never reads the
//! whole image back to show a pixel.

use std::sync::{Arc, Mutex, PoisonError};

use materialcraft_engine::nodes::atomic::MaterialImage;

use super::texel_read::TexelRead;

mod probed;
use probed::Probed;

/// The readout that follows the pointer
pub(super) const POINTER: usize = 0;
/// The readout of the placed sampler
pub(super) const SAMPLER: usize = 1;
/// The readouts that read texels. Each has one read in flight and one kept answer of its own, so a moving pointer
/// never takes the sampler's read or pushes out its answer
const SLOTS: usize = 2;

/// The texels read so far of the image the view shows
#[derive(Default)]
pub(crate) struct TexelProbe {
    shared: Arc<Mutex<Probed>>,
}

impl TexelProbe {
    /// The stored colour of `texel` of `image` for the readout `slot` ([`POINTER`] or [`SAMPLER`]). A texel not read
    /// yet is read in the background, and `wake` runs when it arrives; while the slot's earlier read is in flight the
    /// texel waits for it. An image already on the host answers from there without touching the device.
    pub(super) fn read(&self, image: &Arc<MaterialImage>, texel: [u32; 2], slot: usize, wake: impl FnOnce() + Send + 'static) -> TexelRead {
        if let Some(host) = image.ready_host() {
            return TexelRead::Ready(host.get(i64::from(texel[0]), i64::from(texel[1]), false));
        }

        let mut probed = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        if !probed.holds(image) {
            *probed = Probed { image: Some(Arc::downgrade(image)), ..Probed::default() };
        }
        if let Some((_, color)) = probed.kept.iter().flatten().find(|(at, _)| *at == texel) {
            return color.map_or(TexelRead::Unavailable, TexelRead::Ready);
        }

        let slot = slot.min(SLOTS - 1);
        if probed.pending[slot].is_some() || probed.pending.contains(&Some(texel)) {
            return TexelRead::Pending;
        }

        probed.pending[slot] = Some(texel);
        drop(probed);
        if !Self::spawn(Arc::clone(&self.shared), Arc::clone(image), texel, slot, wake) {
            self.shared.lock().unwrap_or_else(PoisonError::into_inner).pending[slot] = None;
            return TexelRead::Unavailable;
        }

        TexelRead::Pending
    }

    /// Reads `texel` for the readout `slot` on a worker thread; false when no thread could start
    #[cfg(not(target_arch = "wasm32"))]
    fn spawn(shared: Arc<Mutex<Probed>>, image: Arc<MaterialImage>, texel: [u32; 2], slot: usize, wake: impl FnOnce() + Send + 'static) -> bool {
        std::thread::Builder::new()
            .name("material-texel-probe".into())
            .spawn(move || {
                let mut pixel = [[0.0; 4]];
                let read = image.plane.read_texels(&[texel], &mut pixel, None);
                let mut probed = shared.lock().unwrap_or_else(PoisonError::into_inner);

                // Discard stale results after switching images
                if probed.holds(&image) && probed.pending[slot] == Some(texel) {
                    probed.pending[slot] = None;
                    probed.kept[slot] = Some((texel, read.map(|_| pixel[0])));
                }
                drop(probed);
                wake();
            })
            .is_ok()
    }

    /// The browser has no worker threads here; its images are never resident on a device
    #[cfg(target_arch = "wasm32")]
    fn spawn(_: Arc<Mutex<Probed>>, _: Arc<MaterialImage>, _: [u32; 2], _: usize, _: impl FnOnce() + Send + 'static) -> bool {
        false
    }

    /// Forgets every texel, as the view does when it shows nothing
    pub(super) fn clear(&self) {
        *self.shared.lock().unwrap_or_else(PoisonError::into_inner) = Probed::default();
    }
}

#[cfg(test)]
mod counting_plane;

#[cfg(test)]
mod tests {
    use super::counting_plane::CountingPlane;
    use super::*;
    use std::sync::atomic::Ordering;

    use materialcraft_engine::core::OutputFormat;
    use materialcraft_engine::image::Kind;
    use materialcraft_engine::nodes::atomic::MaterialPlane;

    #[test]
    fn a_pixel_readout_reads_one_texel_and_never_the_whole_image() {
        let plane = Arc::new(CountingPlane::default());
        let image = Arc::new(MaterialImage::new([4, 4], Kind::Color, OutputFormat::U16, Arc::clone(&plane) as Arc<dyn MaterialPlane>, || None));
        let probe = TexelProbe::default();
        let (sender, arrived) = std::sync::mpsc::channel();

        assert_eq!(probe.read(&image, [3, 1], POINTER, move || sender.send(()).unwrap()), TexelRead::Pending);
        arrived.recv().unwrap();

        assert_eq!(probe.read(&image, [3, 1], POINTER, || {}), TexelRead::Ready([0.75, 0.25, 0.5, 1.0]));
        assert_eq!(plane.texels.load(Ordering::Relaxed), 1, "the answer is kept for the next pass");
        assert_eq!(plane.downloads.load(Ordering::Relaxed), 0);
        assert!(image.ready_host().is_none());
    }

    #[test]
    fn a_moving_pointer_leaves_the_sampler_its_own_read_and_answer() {
        let plane = Arc::new(CountingPlane::default());
        let image = Arc::new(MaterialImage::new([4, 4], Kind::Color, OutputFormat::U16, Arc::clone(&plane) as Arc<dyn MaterialPlane>, || None));
        let probe = TexelProbe::default();
        let (sender, arrived) = std::sync::mpsc::channel();
        let wake = || {
            let sender = sender.clone();
            move || sender.send(()).unwrap()
        };
        let sampler = TexelRead::Ready([0.5, 0.5, 0.5, 1.0]);

        // Bound the wait in case a request never started
        const READ_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

        // Hold the first read while the pointer moves
        let gate = plane.gate.lock().unwrap();
        assert_eq!(probe.read(&image, [0, 0], POINTER, wake()), TexelRead::Pending);
        assert_eq!(probe.read(&image, [1, 0], POINTER, wake()), TexelRead::Pending);
        assert_eq!(probe.read(&image, [2, 2], SAMPLER, wake()), TexelRead::Pending);
        drop(gate);
        arrived.recv_timeout(READ_WAIT).expect("a requested texel arrives");
        arrived.recv_timeout(READ_WAIT).expect("a requested texel arrives");
        assert_eq!(probe.read(&image, [2, 2], SAMPLER, || {}), sampler, "the sampler's texel was read beside the pointer's");

        for x in 0..4 {
            for y in [1, 3] {
                assert_eq!(probe.read(&image, [x, y], POINTER, wake()), TexelRead::Pending);
                arrived.recv_timeout(READ_WAIT).expect("a requested texel arrives");
            }
        }
        assert_eq!(probe.read(&image, [2, 2], SAMPLER, || {}), sampler, "the pointer's texels did not push out the sampler's");
    }
}
