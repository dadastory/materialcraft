//! The toolbar above the image: what is shown, where it goes, and which panels are open

use std::sync::Arc;

use craft_behavior::IconId;
use craft_ui::bars::{Bar, BarKind};
use craft_ui::buttons::{IconButton, PopupMark, ToggleButton};
use craft_ui::contract::{Bind, PopupKind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft_ui::display::Divider;
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::primitives::IconSpec;
use craft_ui::runtime::commands::{ClipItem, ClipboardHandle};
use egui::Ui;
use serde_json::json;

use super::output_choice::OutputChoice;
use super::shown::Shown;
use crate::MaterialCraftApp;
use crate::i18n::tr;

/// What a control of the bar asked for this pass, applied after the bar: the bar's body and its trailing group are
/// two closures, so neither holds the app.
enum Act {
    /// Run `view.2d` with these parameters.
    View(serde_json::Value),
    /// Choose a background image file, or remove the one in use.
    #[cfg(not(target_arch = "wasm32"))]
    Background,
    /// Save the shown image to a file.
    #[cfg(not(target_arch = "wasm32"))]
    Save,
    /// Put the shown image on the clipboard.
    Copy,
}

fn icon(name: &'static str) -> IconSpec<'static> {
    IconSpec::svg(IconId::new(name))
}

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, shown: Option<&Shown>) {
    let view = app.session.view2d.clone();
    let full_image = shown.is_some_and(|image| image.refining_to.is_none());
    let choices = shown.map(|shown| OutputChoice::all(app, shown)).unwrap_or_default();
    let mut acts = Vec::new();

    Bar::new(tr("2D view tools"), BarKind::Tool).compact().show(ui, |ui, _| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let in_use = view.background.is_some();
            let name = if in_use { tr("Remove the background image") } else { tr("Background image...") };
            if IconButton::new(icon("image")).label(name).tooltip(name).selected(in_use).show(ui).clicked() {
                acts.push(Act::Background);
            }
            if IconButton::new(icon("save")).label(tr("Save image...")).tooltip(tr("Save image...")).enabled(full_image).show(ui).clicked() {
                acts.push(Act::Save);
            }
        }
        let copy = tr("Copy image to the clipboard");
        if IconButton::new(icon("copy")).label(copy).tooltip(copy).enabled(full_image).show(ui).clicked() {
            acts.push(Act::Copy);
        }
        if let Some(parameters) = output_menu(ui, &choices) {
            acts.push(Act::View(parameters));
        }
        Divider::vertical().show(ui);

        let mut uv = view.uv;
        ToggleButton::new("UV", Bind::bound(&mut uv)).tooltip(tr("Draw the UV layout of the 3D view's mesh over the image")).show(ui);
        if uv != view.uv {
            acts.push(Act::View(json!({"uv": uv})));
        }
        for (glyph, name, parameter, on) in
            [("info", "Image information", "information", view.information), ("chart_line", "Histogram", "histogram", view.histogram)]
        {
            if IconButton::new(icon(glyph)).label(tr(name)).tooltip(tr(name)).selected(on).show(ui).clicked() {
                acts.push(Act::View(json!({parameter: !on})));
            }
        }
    });

    for act in acts {
        match act {
            Act::View(parameters) => {
                app.run("view.2d", parameters);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Act::Background => background_image(app),
            #[cfg(not(target_arch = "wasm32"))]
            Act::Save => super::save_image(app),
            Act::Copy => {
                copy_image(app, ui.ctx());
            }
        }
    }
}

/// Choose an image file to draw behind transparent pixels, or remove the one in use
#[cfg(not(target_arch = "wasm32"))]
fn background_image(app: &mut MaterialCraftApp) {
    if app.session.view2d.background.is_some() {
        app.run("view.2d", json!({"background": serde_json::Value::Null}));
    } else {
        let dialog = craft_host::PickRequest::open("import").filter("Images", &["png", "jpg", "jpeg", "tga", "bmp", "tif", "tiff", "exr", "hdr", "dds", "svg"]);
        crate::native_dialogs::ask(app, dialog, crate::native_dialogs::Then::BackgroundImage);
    }
}

/// Put the image on the clipboard as the view draws it; `None` when nothing was copied (no image, a refused buffer, a
/// clipboard that would not take it), each with a toast saying so.
pub(crate) fn copy_image(app: &mut MaterialCraftApp, context: &egui::Context) -> Option<serde_json::Value> {
    let snapshot = match super::copy_snapshot(app) {
        Ok(snapshot) => snapshot?,
        Err(message) => {
            app.toast(message.to_owned(), false);
            return None;
        }
    };
    let (result, output) = app.run_with_display_snapshot("view.2d.copyImage", json!({}), snapshot);
    let (width, height, pixels, premultiplied) = output?.into_image()?;

    let size = [width as usize, height as usize];
    let image = if premultiplied { egui::ColorImage::from_rgba_premultiplied(size, &pixels) } else { egui::ColorImage::from_rgba_unmultiplied(size, &pixels) };
    match ClipboardHandle::of(context).offer(&[ClipItem::Image(Arc::new(image))]) {
        Ok(_) => {
            app.toast(tr("Image copied to the clipboard"), false);
            result
        }
        Err(error) => {
            app.toast(format!("{}: {error}", tr("The image could not be copied")), true);
            None
        }
    }
}

/// Choose what the view shows: another output of the graph when an output node is shown, else another output of the
/// shown node. Returns the `view.2d` parameters of the row picked this pass.
fn output_menu(ui: &mut Ui, choices: &[OutputChoice]) -> Option<serde_json::Value> {
    let name = tr("Select output");
    let opener = IconButton::new(icon("open")).label(name).tooltip(name).popup(PopupKind::Menu).popup_mark(PopupMark::Menu).enabled(choices.len() > 1).show(ui);

    // Measuring the button must not clear the open menu's keyboard shortcuts and trigger another repaint
    if !craft_ui::runtime::measure::effect(ui.ctx(), "2D output menu") {
        return None;
    }

    let mut chosen = None;
    Menu::new(name).values().opened_by(&opener.response, Trigger::Press).show(ui, |ui, _| {
        for choice in choices {
            if MenuItem::new(choice.label.clone()).radio_mark(choice.current).show(ui).ran {
                chosen = Some(choice.parameters.clone());
            }
        }
    });
    chosen
}
