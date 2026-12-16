use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, CollectionEvent, Entry, SelectMode, Show as _, ShowCollection as _, Trigger};
use craft_ui::list::{List, ListRow, RowEvent, TrailingFace, TrailingPart};
use craft_ui::menu::Menu;
use craft_ui::pickers::Select;
use egui::Ui;
use materialcraft_engine::core::{Node, Value, ValueType};
use serde_json::json;

use crate::{MaterialCraftApp, edit_commit, i18n::tr};

/// The entries of a value-type menu: the index into `ValueType::ALL` stands for the type.
fn type_entries() -> Vec<Entry<usize>> {
    ValueType::ALL.iter().enumerate().map(|(index, value_type)| Entry::new(index, tr(value_type.label()))).collect()
}

/// The "Value inputs" section: a list of the input values with a trailing Remove part, and the Add menu.
pub(crate) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, node: &Node) {
    crate::properties::section_closed(ui, "value-inputs", tr("Value inputs"), |ui| {
        let entries: Vec<(String, ValueType)> = node.input_values.iter().map(|(name, kind)| (name.clone(), *kind)).collect();
        let source = craft_behavior::keyed(&entries, |entry: &(String, ValueType)| entry.0.clone());
        // The Properties panel scrolls, so the list takes its rows' height (16.3).
        let response = List::new(tr("Value inputs")).select(SelectMode::Single).natural_height(true).show_items(ui, &source, &mut |name, _| {
            let kind = entries.iter().find(|(entry, _)| entry == name).map_or("", |(_, kind)| kind.label());
            ListRow::new(materialcraft_engine::eval::value_input_label(name)).trailing(tr(kind)).trailing_part(
                TrailingPart::new(0),
                TrailingFace::Strong(tr("Remove").into()),
                tr("Remove"),
            )
        });
        for event in response.events {
            if let CollectionEvent::Item(name, RowEvent::Trailing { .. }) = event {
                app.run("graph.node.value_input", json!({"id": node.id.0, "name": name, "remove": true}));
            }
        }

        let add = Button::new(tr("Add value input")).show(ui);
        let picked = Menu::new(tr("Add value input")).opened_by(&add.response, Trigger::Press).pick(ui, &type_entries()).picked;
        if let Some(value_type) = picked.and_then(|index| ValueType::ALL.get(index)) {
            // The free-name rule: the first of value1..value65 not in use.
            let name = (1..=65).map(|index| format!("value{index}")).find(|name| !node.input_values.contains_key(name));
            if let Some(name) = name {
                app.run("graph.node.value_input", json!({"id": node.id.0, "name": name, "type": value_type.label()}));
            }
        }
    });
}

/// The default value row of an input-value node: its type and its value.
pub(crate) fn default_value(app: &mut MaterialCraftApp, ui: &mut Ui, node: &Node) {
    let value = node.params.get("default").cloned().unwrap_or(Value::Float(0.0));
    let kind = ValueType::ALL.iter().position(|candidate| Some(*candidate) == ValueType::of(&value)).unwrap_or(0);
    let picked = Select::new(tr("Value type"), Bind::given(kind), &type_entries()).show(ui).events;
    let picked = picked.map(|index| ValueType::ALL.get(index).map_or(Value::Float(0.0), |kind| kind.default_value()));
    let _ = edit_commit::send(app, &picked, "graph.node.param", |value| json!({"id": node.id.0, "param": "default", "value": value}));
    let edited = crate::value_editor::show(ui, &value);
    let _ = edit_commit::send(app, &edited, "graph.node.param", |value| json!({"id": node.id.0, "param": "default", "value": value}));
}
