use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::{DocKey, value::EditEvents};
use craft_color_ui::ui::{ColorPopover, PickedColor};
use craft_theme::Srgba;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, FieldLayout, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::form::Field;
use craft_ui::text::TextField;
use egui::Ui;
use serde_json::json;

/// A caption above a text field that fills the width. The field keeps its own accessible `name`; the caption
/// describes it.
pub(super) fn text_row(ui: &mut Ui, caption: &'static str, name: &'static str, value: &str, lines: usize, doc_key: Option<DocKey>) -> EditEvents<String> {
    Field::new(caption)
        .layout(FieldLayout::Above)
        .show(ui, |ui, _| {
            let mut field = TextField::new(name, Bind::given(value.to_owned())).lines(lines).sizing(Sizing::FillWidth).keeps_name(true);
            if let Some(key) = doc_key {
                field = field.doc_key(key);
            }
            field.show(ui).events
        })
        .inner
        .unwrap_or_default()
}

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, id: u64) {
    let Some(frame) = app.session.annotation_target.items(&app.session).ok().and_then(|items| items.frames.into_iter().find(|frame| frame.id == id)) else {
        return;
    };

    crate::properties::section(ui, "frame-parameters", tr("Parameters"), |ui| {
        let events = Checkbox::new(Bind::given(frame.title_visible)).label(tr("Title Visible")).show(ui).events;
        let _ = crate::edit_commit::send(app, &events, "graph.frame.edit", |v| json!({"id": id, "titleVisible": v}));

        let events = text_row(ui, tr("Title"), "Frame title", &frame.title, 1, None);
        let _ = crate::edit_commit::send(app, &events, "graph.frame.edit", |v| json!({"id": id, "title": v}));

        let events = Field::new(tr("Frame Color"))
            .layout(FieldLayout::Above)
            .show(ui, |ui, _| {
                ColorPopover::new(tr("Frame Color"), Bind::given(PickedColor::rgb(Srgba::from_array(frame.color))))
                    .picker(|picker| picker.alpha(true))
                    .show(ui)
                    .events
            })
            .inner
            .unwrap_or_default();
        let _ = crate::edit_commit::send(app, &events, "graph.frame.edit", |v| json!({"id": id, "color": v.color.to_array()}));

        let events = text_row(ui, tr("Description"), "Frame description", &frame.description, 8, None);
        let _ = crate::edit_commit::send(app, &events, "graph.frame.edit", |v| json!({"id": id, "description": v}));
    });
}
