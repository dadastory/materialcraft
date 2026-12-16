use craft_behavior::canvas::CanvasView;
use craft_behavior::kurbo::{Point, Size};
use serde::{Deserialize, Serialize};

/// The 2D view's camera: the image pixel at the view's centre, the zoom in points per image pixel, and whether the
/// view follows the fit until the user moves it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Raw")]
pub struct ImageCamera {
    /// The image point at the centre of the view, in image pixels.
    pub center: [f64; 2],
    /// Points per image pixel.
    pub zoom: f64,
    /// Fit the image to the view (until the user zooms or pans).
    pub fit: bool,
}

/// The saved shape as read: an `offset` names the older `{zoom, offset, fit}` camera, whose offset was in screen
/// points from the view's centre and has no meaning for a centre in image pixels.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Raw {
    center: Option<[f64; 2]>,
    zoom: Option<f64>,
    offset: Option<[f32; 2]>,
    fit: Option<bool>,
}

impl From<Raw> for ImageCamera {
    fn from(raw: Raw) -> Self {
        let camera = ImageCamera::default();
        if raw.offset.is_some() {
            return camera;
        }
        ImageCamera { center: raw.center.unwrap_or(camera.center), zoom: raw.zoom.unwrap_or(camera.zoom), fit: raw.fit.unwrap_or(camera.fit) }
    }
}

impl ImageCamera {
    /// The live view of this camera in `rect`: `center` at the rect's centre at `zoom`. A zoom that is not a positive
    /// number shows one point per pixel and a centre that is not finite the image's origin, so a view never divides
    /// by nothing; the zoom range itself is the canvas's, whose floor lets a fit go below the lowest rung.
    pub fn view(self, rect: egui::Rect) -> CanvasView {
        let zoom = if self.zoom.is_finite() && self.zoom > 0.0 { self.zoom } else { 1.0 };
        let [x, y] = self.center.map(|v| if v.is_finite() { v } else { 0.0 });
        CanvasView::new(rect, Point::new(x, y), zoom)
    }

    /// The saved camera of a live view; `fit` says whether it still follows the fitted view.
    pub fn from_view(view: &CanvasView, fit: bool) -> ImageCamera {
        ImageCamera { center: [view.center.x, view.center.y], zoom: view.zoom, fit }
    }

    /// The camera with a finite centre and a zoom inside the 2D view's zoom range, in points per pixel (state set from
    /// outside can hold a zoom of 0 or NaN).
    pub fn sanitized(self) -> ImageCamera {
        self.sanitized_for(Size::ZERO)
    }

    /// [`sanitized`](Self::sanitized) for an image of `image` pixels: the zoom may go below the lowest rung down to the
    /// image's shorter side being 2 pixels, as the canvas allows a fit. With no image size the floor is the lowest rung.
    pub fn sanitized_for(self, image: Size) -> ImageCamera {
        let center = self.center.map(|v| if v.is_finite() { v.clamp(-1.0e9, 1.0e9) } else { 0.0 });
        // The scheme unscaled counts in points per pixel, the unit of `zoom`.
        let zoom = if self.zoom.is_finite() { crate::view2d::ZOOM_SCHEME.clamp(self.zoom, image) } else { 1.0 };
        ImageCamera { center, zoom, fit: self.fit }
    }
}

impl Default for ImageCamera {
    fn default() -> Self {
        ImageCamera { center: [0.0, 0.0], zoom: 1.0, fit: true }
    }
}
