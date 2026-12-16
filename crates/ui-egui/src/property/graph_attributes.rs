use super::section;
use crate::edit_commit::commit_only;
use crate::{MaterialCraftApp, i18n::tr};
use craft_ui::contract::{Bind, FieldLayout, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::form::Field;
use craft_ui::text::TextField;
use materialcraft_engine::GraphTarget;
use serde_json::json;

/// The attribute fields of a graph: a function graph shows all nine, a material graph its identifier and label.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut egui::Ui, target: GraphTarget) {
    let Ok(graph) = target.get(&app.session) else { return };
    let function = graph.function.is_some();
    let rows: Vec<(&'static str, &'static str, String)> = [
        ("name", "Identifier", &graph.name),
        ("description", "Description", &graph.attributes.description),
        ("category", "Category", &graph.attributes.category),
        ("label", "Label", &graph.attributes.label),
        ("author", "Author", &graph.attributes.author),
        ("authorUrl", "Author URL", &graph.attributes.author_url),
        ("tags", "Tags", &graph.attributes.tags),
        ("group", "Group", &graph.attributes.group),
        ("userData", "User Data", &graph.attributes.user_data),
    ]
    .into_iter()
    .filter(|(key, ..)| function || matches!(*key, "name" | "label"))
    .map(|(key, label, current)| (key, label, current.clone()))
    .collect();

    section(ui, "graph-attributes", tr("Attributes"), |ui| {
        for (key, label, current) in &rows {
            let key = *key;
            let _ = Field::new(tr(label)).layout(FieldLayout::Above).id_salt(key).show(ui, |ui, _| {
                let mut field = TextField::new(tr(label), Bind::given(current.clone())).sizing(Sizing::FillWidth);
                if key == "description" {
                    field = field.lines(6);
                }
                let events = field.show(ui).events;
                let command = if key == "name" { "graph.rename" } else { "graph.attributes" };
                let _ = commit_only(app, &events, command, |text| json!({"document": target.document, "graph": target.graph, key: text}));
            });
        }
    });
}
