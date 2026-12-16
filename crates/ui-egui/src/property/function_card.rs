//! The body of a function parameter in the Properties panel: a button to the function graph editor and the function
//! as JSON for copy and paste.

use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::IconId;
use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Shade, Text};
use craft_ui::layout_components::Row;
use craft_ui::style::{TypeRole, Variant};
use craft_ui::text::TextField;
use egui::Ui;
use materialcraft_engine::core::{FunctionGraph, NodeId, Value};
use serde_json::json;

/// The function parameter `param` of `node`: a button opening its function graph editor, the node count, and a
/// section holding the function as JSON with Apply and Revert. Text under edit lives in `app.function_json`, one
/// draft per graph, node and parameter, until it is applied or reverted; Apply and Revert act on the shown draft only.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, node: NodeId, param: &str, function: &FunctionGraph) {
    if Button::new(tr("Edit function graph...")).icon(IconId::new("flow-arrow")).variant(Variant::PRIMARY).show(ui).clicked() {
        crate::graph::subgraph_navigation::open_function(app, node, crate::function::FunctionTarget::Parameter(param.to_string()));
    }
    Text::new(format!("{} {}", function.nodes.len(), tr("function nodes"))).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
    super::section_closed(ui, "function-json", tr("As JSON"), |ui| {
        let key = (materialcraft_engine::GraphTarget::active(&app.session), node, param.to_owned());
        let shown = app.function_json.get(&key).cloned().unwrap_or_else(|| serde_json::to_string_pretty(function).unwrap_or_default());
        let mut text = shown.clone();
        TextField::new(tr("Function JSON"), Bind::bound(&mut text)).lines(8).mono().show(ui);
        if text != shown {
            app.function_json.insert(key.clone(), text.clone());
        }
        let (mut apply, mut revert) = (false, false);
        Row::new().show(ui, |ui, _| {
            apply = Button::new(tr("Apply")).show(ui).clicked();
            revert = Button::new(tr("Revert")).show(ui).clicked();
        });
        if apply {
            match serde_json::from_str::<FunctionGraph>(&text) {
                Ok(graph) => {
                    let value = serde_json::to_value(Value::Function(Box::new(graph))).unwrap_or_default();
                    app.run("graph.node.param", json!({"id": node.0, "param": param, "value": value}));
                    app.function_json.remove(&key);
                }
                Err(error) => app.toast(format!("{}: {error}", tr("Bad function")), true),
            }
        }
        if revert {
            app.function_json.remove(&key);
        }
    });
}
