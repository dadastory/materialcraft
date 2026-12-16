use super::frame_properties::text_row;
use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::DocKey;
use craft_ui::runtime::focus::{self, FocusTarget};
use egui::Ui;
use serde_json::json;

/// The pin description field, so a library pin drop can focus it.
const PIN_DESCRIPTION: DocKey = DocKey::new("materialcraft.pin-description");

/// The SBS pin label is edited as its Description property.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, id: u64) {
    let Some(name) =
        app.session.annotation_target.items(&app.session).ok().and_then(|items| items.pins.into_iter().find(|pin| pin.id == id)).map(|pin| pin.name)
    else {
        return;
    };

    crate::properties::section(ui, "pin-parameters", tr("Parameters"), |ui| {
        let events = text_row(ui, tr("Description"), "Navigation Pin description", &name, 4, Some(PIN_DESCRIPTION));
        // The flag stays until a real (not measuring) pass takes the request.
        if app.graph.pin_description_focus == Some(id) && focus::request(ui.ctx(), FocusTarget::Doc(PIN_DESCRIPTION)) {
            app.graph.pin_description_focus = None;
        }
        let _ = crate::edit_commit::send(app, &events, "graph.pin.edit", |v| json!({"id": id, "description": v}));
    });
}
