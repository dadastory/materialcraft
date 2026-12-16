//! The toolbar below the image: how the pixels are shown on the left, tiling and zoom on the right

use craft_behavior::IconId;
use craft_behavior::kurbo::Size;
use craft_ui::bars::{Bar, BarKind};
use craft_ui::buttons::{Button, IconButton, ToggleButton};
use craft_ui::canvas::{ViewCommands, ViewTarget};
use craft_ui::contract::{Bind, PopupKind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::primitives::IconSpec;
use craft_ui::runtime::env::Env;
use craft_ui::text::ZoomField;
use egui::{Rect, Ui, vec2};
use serde_json::json;

use super::shown::Shown;
use crate::MaterialCraftApp;
use crate::i18n::tr;
use crate::state::ImageCamera;

/// The channels the view can show: the `view.2d` id and label.
pub(crate) const CHANNELS: [(&str, &str); 5] = [("rgba", "RGB"), ("r", "Red"), ("g", "Green"), ("b", "Blue"), ("a", "Alpha")];

/// What a control of the bar asked for this pass, applied after the bar: the bar's body and its trailing group are
/// two closures, so neither holds the app.
enum Act {
    /// Run `view.2d` with these parameters.
    View(serde_json::Value),
    /// Apply a view command to the shown image's view.
    Zoom(ViewCommands),
    /// Take the zoom field's view.
    Field(craft_behavior::CanvasView),
    /// Fit again, until the view moves.
    Fit,
}

fn icon(name: &'static str) -> IconSpec<'static> {
    IconSpec::svg(IconId::new(name))
}

/// A toggle button for one boolean `view.2d` setting, named by its tooltip text
fn setting(ui: &mut Ui, acts: &mut Vec<Act>, glyph: &'static str, name: &'static str, parameter: &str, on: bool, enabled: bool) {
    let mut value = on;
    ToggleButton::new(tr(name), Bind::bound(&mut value)).icon(icon(glyph)).icon_only().tooltip(tr(name)).enabled(enabled).show(ui);
    if value != on {
        acts.push(Act::View(json!({parameter: value})));
    }
}

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, shown: Option<&Shown>) {
    let settings = app.session.view2d.clone();
    let channel = settings.channel.clone();
    // Zoom In, Zoom Out and 1:1 keep the view's centre, so any rect with area places it; the canvas puts it in its own.
    let unit = Rect::from_min_size(egui::Pos2::ZERO, vec2(1.0, 1.0));
    let image = shown.map(|shown| (super::viewport::image_view(app, unit, shown.size), Size::new(f64::from(shown.size[0]), f64::from(shown.size[1]))));
    let fit = app.ui.image_camera.fit;
    let mut body_acts = Vec::new();
    let mut trailing_acts = Vec::new();

    Bar::new(tr("2D view display"), BarKind::Options).compact().trailing(|ui, _| zoom_controls(ui, &mut trailing_acts, &settings, image, fit)).show(
        ui,
        |ui, _| {
            channel_menu(ui, &mut body_acts, &channel);

            // The backdrop and alpha handling only act with all channels; the bar keeps its members either way
            let all_channels = channel == "rgba";
            setting(ui, &mut body_acts, "grid", "Show a checkerboard behind transparent pixels", "checkerboard", settings.checkerboard, all_channels);
            setting(ui, &mut body_acts, "blend", "The colors are already multiplied by their alpha", "premultiplied", settings.premultiplied, all_channels);
            setting(ui, &mut body_acts, "monitor", "The values are sRGB encoded; off shows them as linear light", "srgb", settings.srgb, true);
        },
    );

    let ppp = ui.ctx().pixels_per_point();
    let scheme = Env::of(ui).view().get::<craft_behavior::ZoomScheme>();
    for act in body_acts.into_iter().chain(trailing_acts) {
        match act {
            Act::View(parameters) => {
                app.run("view.2d", parameters);
            }
            Act::Fit => app.ui.image_camera = ImageCamera::default(),
            Act::Field(view) => app.ui.image_camera = ImageCamera::from_view(&view, false),
            Act::Zoom(command) => {
                let Some((mut view, document)) = image else { continue };
                command.apply(&mut view, &ViewTarget::new(document), None, ppp, &scheme);
                app.ui.image_camera = ImageCamera::from_view(&view, false);
            }
        }
    }
}

/// The channel button and its menu of radio rows
fn channel_menu(ui: &mut Ui, acts: &mut Vec<Act>, current: &str) {
    let label = CHANNELS.iter().find(|(id, ..)| *id == current).map_or("RGB", |(_, label)| label);
    let opener = Button::new(tr(label))
        .trailing_icon(craft_ui::controls::disclosure::DisclosureGlyph::menu_button())
        .popup(PopupKind::Menu)
        .selected(current != "rgba")
        .tooltip(tr("Channels shown"))
        .description(tr("Channels shown"))
        .show(ui);

    // The measuring pass has no rows and would clear the open menu's keyboard shortcuts
    if !craft_ui::runtime::measure::effect(ui.ctx(), "2D channel menu") {
        return;
    }

    let mut picked = None;
    Menu::new(tr("Channels shown")).values().opened_by(&opener.response, Trigger::Press).show(ui, |ui, _| {
        for (id, label) in CHANNELS {
            if MenuItem::new(tr(label)).radio_mark(current == id).show(ui).ran {
                picked = Some(id);
            }
        }
    });
    if let Some(id) = picked {
        acts.push(Act::View(json!({"channel": id})));
    }
}

/// In reading order: tiling, sizing, Fit, 1:1, Zoom out, the zoom field, Zoom in and the zoom lock at the end
fn zoom_controls(ui: &mut Ui, acts: &mut Vec<Act>, settings: &materialcraft_engine::View2d, image: Option<(craft_behavior::CanvasView, Size)>, fit: bool) {
    let has_image = image.is_some();
    setting(ui, acts, "grid_small", "Repeat the image to check its tiling", "tiled", settings.tiled, true);
    setting(ui, acts, "ruler", "Show the image in the proportions of the graph's physical size", "physicalSize", settings.physical_size, true);

    if IconButton::new(icon("maximize_2")).label(tr("Fit")).tooltip(tr("Fit")).selected(fit).enabled(has_image).show(ui).clicked() {
        acts.push(Act::Fit);
    }
    if Button::new("1:1").tooltip(tr("Actual pixels")).enabled(has_image).show(ui).clicked() {
        acts.push(Act::Zoom(ViewCommands::ActualPixels));
    }
    if IconButton::new(icon("minus")).label(tr("Zoom out")).tooltip(tr("Zoom out")).enabled(has_image).show(ui).clicked() {
        acts.push(Act::Zoom(ViewCommands::ZoomOut));
    }
    let field = ZoomField::new(tr("Zoom"), image.map(|(view, _)| view), image.map_or(Size::ZERO, |(_, document)| document)).show(ui);
    if let Some(view) = field.view.value() {
        acts.push(Act::Field(*view));
    }
    if IconButton::new(icon("plus")).label(tr("Zoom in")).tooltip(tr("Zoom in")).enabled(has_image).show(ui).clicked() {
        acts.push(Act::Zoom(ViewCommands::ZoomIn));
    }

    let lock = if settings.maintain_zoom { "lock" } else { "lock_open" };
    setting(ui, acts, lock, "Keep the zoom when the image size changes; off keeps the image's size on screen", "maintainZoom", settings.maintain_zoom, true);
}
