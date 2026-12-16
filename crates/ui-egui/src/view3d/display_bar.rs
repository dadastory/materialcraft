//! The bar under the 3D view: the channels and the color space of the picture on the left, the
//! scene on the right

use std::cell::RefCell;

use craft_behavior::IconId;
use craft_ui::bars::{Bar, BarKind};
use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Entry, PopupKind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft_ui::controls::disclosure::DisclosureGlyph;
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::pickers::Select;
use egui::Ui;
use materialcraft_engine::geom::view::{ColorSpace, ViewChannels};
use materialcraft_engine::view_cmds::SCENES;
use serde_json::json;

use crate::MaterialCraftApp;
use crate::i18n::tr;

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    // The body and the trailing group are both held by the bar for the pass, and each runs on its own.
    let app = RefCell::new(app);
    let _ = Bar::new(tr("3D view display"), BarKind::Options).trailing(|ui, _| scene_menu(&mut app.borrow_mut(), ui)).show(ui, |ui, _| {
        let app = &mut app.borrow_mut();
        channel_menu(app, ui);
        color_space_menu(app, ui);
    });
}

/// Choose the color channels shown, or the material's alpha in their place
fn channel_menu(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let view = &app.session.view3d;
    let (channels, alpha) = (view.view_channels, view.alpha_view);
    let label = if alpha { "Alpha" } else { channels.label() };
    let button = Button::new(tr(label))
        .trailing_icon(DisclosureGlyph::menu_button())
        .popup(PopupKind::Menu)
        .selected(alpha || channels != ViewChannels::Rgb)
        .description(tr("Channels shown").to_string())
        .tooltip(tr("Channels shown"))
        .show(ui);

    Menu::new(tr("Channels shown")).opened_by(&button.response, Trigger::Press).show(ui, |ui, _| {
        for &choice in ViewChannels::ALL {
            if MenuItem::new(tr(choice.label())).radio_mark(!alpha && channels == choice).show(ui).ran {
                app.run("view.3d", json!({"viewChannels": choice.id(), "alphaView": false}));
            }
        }
        if MenuItem::new(tr("Alpha")).radio_mark(alpha).show(ui).ran {
            app.run("view.3d", json!({"alphaView": true}));
        }
    });
}

/// Choose how rendered light becomes display colors
fn color_space_menu(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let entries: Vec<Entry<String>> = ColorSpace::ALL.iter().map(|space| Entry::new(space.id().to_string(), tr(space.label()))).collect();
    let current = app.session.view3d.color_space.id().to_string();
    let picked = Select::new(tr("Color space"), Bind::given(current), &entries).show(ui);
    if let Some(space) = picked.events.committed() {
        app.run("view.3d", json!({"colorSpace": space}));
    }
}

fn scene_menu(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let entries: Vec<Entry<String>> = SCENES.iter().map(|(id, label)| Entry::new((*id).to_string(), tr(label)).icon(IconId::new("sphere"))).collect();
    let current = app.session.view3d.scene.clone();
    // The custom mesh is no entry: the face shows its name as the placeholder.
    let picked = Select::new(tr("Scene"), Bind::given(current), &entries).placeholder(super::scene_label(app)).show(ui);
    if let Some(scene) = picked.events.committed() {
        app.run("view.3d", json!({"scene": scene}));
    }
}
