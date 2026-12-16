//! The 2D view: one node output at full preview resolution. A toolbar above the image (background
//! image, save, copy, output choice, UV overlay and the two panels), the image with pan and zoom,
//! the Information and Histogram panels under it, and a toolbar below (channels, backdrop and
//! color handling on the left; tiling, sizing and zoom on the right).

mod bottom_toolbar;
#[cfg(not(target_arch = "wasm32"))]
mod device_display;
#[cfg(not(target_arch = "wasm32"))]
mod device_picture;
mod display;
mod histogram;
mod histogram_panel;
mod histogram_selection;
mod image_source;
mod information_panel;
mod output_choice;
mod picture_source;
mod pixel_readout;
mod shown;
mod shown_image;
#[cfg(not(target_arch = "wasm32"))]
mod suspended_preview;
mod texel_probe;
mod texel_read;
mod top_toolbar;
mod uv_overlay;
mod view2d_state;
mod viewport;

use craft_behavior::canvas::{ZoomFloor, ZoomScheme};
use craft_behavior::kurbo::Point;
use craft_keymap::CommandRef;
use craft_tracked::Tracked;
use craft_ui::contract::{LeastHeight, MostHeight, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::display::Divider;
use craft_ui::layout_components::{Row, Stack};
use craft_ui::rails::{LastUsed, RailTool, ToolRail, ToolSlot};
use craft_ui::runtime::env::with_env;
use egui::{Rect, Ui};
use serde_json::json;

use crate::MaterialCraftApp;
use crate::commands::VIEW2D_SCOPE;
use crate::i18n::tr;
use crate::state::ImageCamera;
pub(crate) use bottom_toolbar::CHANNELS;
pub(crate) use picture_source::displayed_node;
use shown::Shown;
pub use view2d_state::View2dState;

/// The most of the view's height the panels take, so a short view keeps showing the image
const PANELS_SHARE: f32 = 0.5;
/// The shares of the panel row the Information and Histogram panels take side by side
const INFORMATION_WEIGHT: f32 = 55.0;
const HISTOGRAM_WEIGHT: f32 = 45.0;

/// How many zoom rungs the 2D view steps through: `0.02 × 1.2ⁿ` up to 64 points per pixel.
const RUNG_COUNT: usize = 45;

/// The rungs `0.02 × 1.2ⁿ`, in points per image pixel.
const RUNGS: [f64; RUNG_COUNT] = rungs();

const fn rungs() -> [f64; RUNG_COUNT] {
    let mut rungs = [0.0; RUNG_COUNT];
    let (mut at, mut rung) = (0, 0.02);
    while at < RUNG_COUNT {
        rungs[at] = rung;
        rung *= 1.2;
        at += 1;
    }
    rungs
}

/// The 2D view's zoom range in points per image pixel: Zoom In and Out step by 1.2 from 2 % up to 6400 %, and a fit
/// may go below the lowest rung until the image's shorter side is 2 pixels. Used unscaled it counts in points per
/// pixel (`ImageCamera::sanitized`); the canvas takes it `.with_hundred(pixels_per_point)`, so 100 % is one point per
/// image pixel at any interface scale.
pub const ZOOM_SCHEME: ZoomScheme = ZoomScheme::new(&RUNGS, ZoomFloor::ShorterSide(2.0), 64.0);

/// The tools of the strip beside the image: the color sampler is the only one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, craft_ui::contract::MemoProps, craft_ui::contract::PlainData)]
enum StripTool {
    Sampler,
}

/// The window title of the 2D view: what it shows, then the view's name.
pub fn title(app: &MaterialCraftApp) -> String {
    let name = app.session.view2d_target().and_then(|(node, _)| shown_name(app, node));
    format!("{} - {}", name.unwrap_or_default(), tr("2D View"))
}

/// The name of what is shown: the port of a node with several outputs, else the node
fn shown_name(app: &MaterialCraftApp, node: materialcraft_engine::core::NodeId) -> Option<String> {
    let ports = app.session.output_ports(node);
    if ports.len() > 1 {
        let port = if app.session.view2d.node == Some(node) { app.session.view2d.port } else { 0 };
        if let Some(name) = ports.get(port) {
            return Some(name.clone());
        }
    }

    app.session.graph().ok()?.node(node).ok().map(crate::graph::node_label)
}

/// Pan in the same coordinates the viewport uses to display the physical image.
pub(crate) fn current_view(app: &MaterialCraftApp, area: Rect) -> Option<craft_behavior::CanvasView> {
    Some(viewport::image_view(app, area, app.view2d.image_size?))
}

/// The shown image's rect, computed from the `ImageCamera` view in `area`; `None` with no image.
pub(crate) fn image_rect(app: &MaterialCraftApp, area: Rect) -> Option<Rect> {
    let size = Shown::current(app)?.size;
    let view = viewport::image_view(app, area, size);
    let far = Point::new(f64::from(size[0]), f64::from(size[1]));
    Some(Rect::from_two_pos(view.to_screen(Point::ZERO), view.to_screen(far)))
}

/// The exact displayed frame for clipboard callers, including commands received between draw passes
pub(crate) fn copy_snapshot(app: &MaterialCraftApp) -> Result<Option<materialcraft_engine::DisplaySnapshot>, &'static str> {
    let Some(shown) = Shown::current(app) else { return Ok(None) };
    if shown.refining_to.is_some() {
        return Err(tr("The full-resolution image is not ready yet"));
    }
    if app.view2d.shown.is_none() && app.view2d.device_shown.is_none() {
        return Ok(None);
    }

    if app.view2d.provisional_size.is_some() || app.view2d.shown_revision != Some(viewport::revision(&shown, &app.session.view2d)) {
        return Err(tr("The updated image has not been drawn yet"));
    }

    // Copying explicitly requests a readback
    let Some((width, height, pixels)) = app.view2d.copied_pixels()? else { return Ok(None) };
    Ok(Some(materialcraft_engine::DisplaySnapshot::image(width, height, pixels, app.view2d.shown_premultiplied)))
}

/// Runs the 2D view's command `id` (`view2d.fit`, `view2d.tiled`, `view2d.channel.*`); true when the id was its own.
/// A held key repeats it, as the view's keys always did.
pub(crate) fn fired(app: &mut MaterialCraftApp, id: &str) -> bool {
    let Some(command) = id.strip_prefix("view2d.") else { return false };
    match command {
        "actualPixels" => {
            app.ui.image_camera.zoom = 1.0;
            app.ui.image_camera.fit = false;
        }
        "fit" => app.ui.image_camera = ImageCamera::default(),
        "tiled" => {
            let tiled = app.session.view2d.tiled;
            app.run("view.2d", json!({"tiled": !tiled}));
        }
        _ => {
            let Some(channel) = command.strip_prefix("channel.").filter(|channel| CHANNELS.iter().any(|(id, ..)| id == channel)) else { return false };
            app.run("view.2d", json!({"channel": channel}));
        }
    }
    true
}

/// The 2D view in `ui`: the top bar, the image, the panel row while an image shows with a panel on, the bottom bar.
/// The bars take their content height and the image fills what they and the panel row leave.
pub fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    Shown::request_host(app, ui.ctx());
    let shown = Shown::current(app);
    let view = &app.session.view2d;
    let (information, histogram) = (shown.is_some() && view.information, shown.is_some() && view.histogram);
    // Read each pass at the use: a window moved to another screen changes the scale.
    let scheme = ZOOM_SCHEME.with_hundred(f64::from(ui.ctx().pixels_per_point()));

    Stack::new().fill().show(ui, |ui, _| {
        top_toolbar::show(app, ui, shown.as_ref());

        with_env(
            ui,
            |scope| {
                scope.values.set(scheme);
            },
            |ui| {
                Row::new().fill().show(ui, |ui, _| {
                    if information {
                        tool_strip(ui);
                    }
                    // The view's keys (F, Space, C/R/G/B/A) reach the scope while the canvas inside it has the focus.
                    Stack::new().fill().command_scope(VIEW2D_SCOPE).show(ui, |ui, _| viewport::show(app, ui, shown.as_ref()));
                });
            },
        );

        if let Some(shown) = &shown
            && (information || histogram)
        {
            panels(app, ui, shown, information, histogram);
        }

        with_env(
            ui,
            |scope| {
                scope.values.set(scheme);
            },
            |ui| bottom_toolbar::show(app, ui, shown.as_ref()),
        );
    });
}

/// The strip of tools beside the image while the Information panel is open: the color sampler, shown active, as it is
/// what the primary button does then.
fn tool_strip(ui: &mut Ui) {
    let tool = RailTool::new(StripTool::Sampler, CommandRef::new("view2d.sampler"));
    let slots = Tracked::new(vec![ToolSlot::new(0, vec![tool])]);
    let last_used = Tracked::new(LastUsed::default());
    ToolRail::new(tr("Color sampler tool"), &slots, &StripTool::Sampler, &last_used).show_column(ui, |_, _| {});
}

/// The Information and Histogram panels side by side, 55 to 45 with a rule between; one alone fills the row. Each
/// panel builds its own `Panel` and takes its share as a weight. The row takes the panels' height, at most its share of
/// the view.
fn panels(app: &mut MaterialCraftApp, ui: &mut Ui, shown: &Shown, information: bool, histogram: bool) {
    Row::new().sizing(Sizing::FillWidth).most_height(MostHeight::Share(PANELS_SHARE)).least_height(LeastHeight::ViewPanels).show(ui, |ui, _| {
        if information {
            information_panel::show(app, ui, shown, INFORMATION_WEIGHT);
        }
        if information && histogram {
            Divider::vertical().show(ui);
        }
        if histogram {
            histogram_panel::show(app, ui, shown, HISTOGRAM_WEIGHT);
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn save_image(app: &mut MaterialCraftApp) {
    let Some(shown) = Shown::current(app).filter(|image| image.refining_to.is_none()) else { return };

    // Only read back the image when saving it
    let Some(image) = shown.image.materialized() else {
        app.toast(tr("The image could not be read from the GPU"), true);
        return;
    };

    let name = shown_name(app, shown.node).unwrap_or_else(|| "image".into());
    let dialog =
        craft_host::PickRequest::save("export").file_name(format!("{name}.png")).filter("PNG", &["png"]).filter("OpenEXR", &["exr"]).filter("TGA", &["tga"]);
    crate::native_dialogs::ask(app, dialog, crate::native_dialogs::Then::SaveImage(Box::new(image)));
}
