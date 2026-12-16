use super::frame_properties::text_row;
use crate::{MaterialCraftApp, i18n::tr};
use egui::Ui;
use serde_json::json;

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, id: u64) {
    let Some(text) = app
        .session
        .annotation_target
        .items(&app.session)
        .ok()
        .and_then(|items| items.comments.into_iter().find(|comment| comment.id == id))
        .map(|comment| comment.text)
    else {
        return;
    };

    crate::properties::section(ui, "comment-parameters", tr("Parameters"), |ui| {
        let events = text_row(ui, tr("Description"), "Comment description", &text, 8, None);
        let _ = crate::edit_commit::send(app, &events, "graph.comment.edit", |v| json!({"id": id, "text": v}));
    });
}
