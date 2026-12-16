//! A parameter's row in the Properties panel: the label, the literal control, and the actions, "Edit function" and
//! inheritance buttons at the row's end.

use crate::{MaterialCraftApp, i18n::tr, i18n::trf};
use craft_behavior::IconId;
use craft_ui::buttons::IconButton;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Trigger};
use craft_ui::display::{Icon, Text};
use craft_ui::layout_components::Row;
use craft_ui::menu::{Menu, MenuPick, MenuRow, menu_rows};
use craft_ui::primitives::IconSpec;
use craft_ui::style::TypeRole;
use egui::Ui;
use materialcraft_engine::{
    core::{BaseParameter, FunctionGraph, Graph, Node, NodeId, ParameterInheritance, Value, ValueType},
    nodes::ParameterDescriptor,
};
use serde_json::json;

/// What a pick in the actions menu does.
#[derive(Clone, Debug, PartialEq)]
enum Action {
    /// Replace the parameter's value by an empty function.
    Empty,
    /// Replace it by a function returning the evaluated value.
    Constant,
    /// Open the function graph editor.
    EditFunction,
    /// Open the graph's exposed input the parameter is bound to.
    EditInput,
    /// Open the Expose dialog for the parameter.
    Expose,
    /// Bind the parameter to the exposed input of that id.
    Bind(String),
    /// Restore the default.
    Reset,
}

/// Opens the Expose dialog for that parameter as the actions menu's Expose row does; `Err` when the node or the
/// parameter is missing or its value cannot be captured.
pub(crate) fn expose(app: &mut MaterialCraftApp, node: NodeId, parameter: &str) -> Result<(), String> {
    let graph = app.session.graph().map_err(|error| error.to_string())?;
    let node = graph.node(node).map_err(|error| error.to_string())?;
    let descriptor = ParameterDescriptor::for_node(&app.session.pkg, node, parameter).ok_or_else(|| format!("the node has no parameter `{parameter}`"))?;
    let evaluated = evaluated(app, node.id, &descriptor.id, None);
    if function(node, &descriptor.id, None).is_some() && evaluated.is_none() {
        return Err(format!("`{parameter}` is driven by a function and has no cooked value to capture"));
    }
    let node = node.id;
    super::ExposeParameterDialog::open(app, node, &descriptor.id, &descriptor.label, evaluated.as_ref());
    Ok(())
}

/// The function that drives a parameter, if any.
fn function<'n>(node: &'n Node, id: &str, base: Option<BaseParameter>) -> Option<&'n FunctionGraph> {
    base.map_or_else(|| node.functions.get(id), |parameter| node.base.functions.get(&parameter))
}

/// The exposed input a parameter is bound to: its function's input that the graph exposes, or, for a node
/// parameter, the node's binding.
fn bound<'n>(node: &'n Node, id: &str, base: Option<BaseParameter>, graph: Option<&Graph>) -> Option<&'n str> {
    function(node, id, base)
        .and_then(FunctionGraph::input_identifier)
        .filter(|identifier| graph.is_some_and(|graph| graph.exposed.iter().any(|input| input.id == *identifier)))
        .or_else(|| base.is_none().then(|| node.bindings.get(id).map(String::as_str)).flatten())
}

/// The cooked value of a parameter, when the preview is current and the node cooked without error.
fn evaluated(app: &MaterialCraftApp, node: NodeId, id: &str, base: Option<BaseParameter>) -> Option<Value> {
    crate::cook::preview_ready(app)
        .then(|| app.session.cooked.nodes.get(&node))
        .flatten()
        .filter(|result| result.error.is_none())
        .and_then(|result| base.map_or_else(|| result.parameters.get(id), |parameter| result.base_values.get(&parameter)))
        .cloned()
}

/// The rows of a parameter's actions menu: what each offers follows from whether the parameter is driven, bound and
/// has a cooked value.
fn actions(
    node: &Node,
    descriptor: &ParameterDescriptor,
    base: Option<BaseParameter>,
    graph: Option<&Graph>,
    evaluated: Option<&Value>,
) -> Vec<MenuRow<Action>> {
    let function = function(node, &descriptor.id, base);
    let bound = bound(node, &descriptor.id, base, graph);
    let driven = function.is_some() || bound.is_some();
    let can_capture = function.is_none() || evaluated.is_some();
    let mut rows: Vec<MenuRow<Action>> =
        vec![Entry::new(Action::Empty, tr("Empty function")).into(), Entry::new(Action::Constant, tr("Constant value")).enabled(can_capture).into()];
    if driven {
        rows.push(Entry::new(Action::EditFunction, tr("Edit function")).into());
    }
    if let Some(input) = bound {
        rows.push(Entry::new(Action::EditInput, format!("{}: {input}", tr("Edit exposed input"))).into());
    }
    if base.is_none() {
        rows.push(Entry::separator().into());
        rows.push(Entry::new(Action::Expose, tr("Expose as new graph input")).enabled(can_capture).into());
        let inputs: Vec<MenuRow<Action>> = graph
            .map(|graph| {
                graph
                    .exposed
                    .iter()
                    .filter(|input| ValueType::of(&input.default) == ValueType::of(&descriptor.default))
                    .map(|input| Entry::new(Action::Bind(input.id.clone()), input.label.clone()).into())
                    .collect()
            })
            .unwrap_or_default();
        if !inputs.is_empty() {
            rows.push(MenuRow::Submenu(tr("Bind to input").into(), inputs));
        }
    }
    rows.push(Entry::separator().into());
    rows.push(Entry::new(Action::Reset, tr("Reset to default")).into());
    rows
}

/// One parameter's row, as production's: `literal`'s caption line and control, or the label's line alone (in the accent
/// tone while the parameter is driven) for a driven or a base parameter, whose control follows the row. The caption
/// line ends with the actions `literal` is handed: the actions menu, "Edit function" while driven and, for a base
/// parameter, the inheritance menu. Returns whether the parameter is driven.
pub(super) fn row(
    app: &mut MaterialCraftApp,
    ui: &mut Ui,
    node: &Node,
    descriptor: &ParameterDescriptor,
    base: Option<BaseParameter>,
    mut literal: impl FnMut(&mut MaterialCraftApp, &mut Ui, super::parameter::Actions<'_>),
) -> bool {
    let (function, bound) = {
        let graph = app.session.graph().ok();
        (function(node, &descriptor.id, base), bound(node, &descriptor.id, base, graph))
    };
    let driven = function.is_some() || bound.is_some();
    let evaluated = evaluated(app, node.id, &descriptor.id, base);
    let rows = actions(node, descriptor, base, app.session.graph().ok(), evaluated.as_ref());

    // A request naming this row opens its menu; the request stays until that menu reports closed.
    let request =
        app.hooks.parameter_menu.as_ref().is_some_and(|request| request.node == node.id && request.param == descriptor.id && request.base == base.is_some());
    let inheritance_request = request && base.is_some() && app.hooks.parameter_menu.as_ref().is_some_and(|request| request.inheritance);
    if request {
        app.hooks.parameter_menu_shown = true;
    }

    // The open binding exists only while a request holds the menu open; the user opens it through its button.
    let hold_actions = request && !inheritance_request;
    let mut menu_open = hold_actions;
    let mut inheritance_menu_open = inheritance_request;
    let mut picked = None;
    let mut edit_clicked = false;
    let mut inheritance_picked = None;
    let mut menu_closed = false;
    let label = tr(&descriptor.label).to_owned();
    // The caption this row draws (a base or driven parameter's) is italic with " *" while the value is unsaved.
    let unsaved = super::caption::saved_node(app, node.id).is_some_and(|saved| match base {
        Some(parameter) => parameter.value(&saved.base) != parameter.value(&node.base),
        None => saved.params.get(&descriptor.id) != node.params.get(&descriptor.id),
    });
    let actions_name = format!("{}: {}", tr("Parameter actions"), descriptor.label);
    ui.push_id((node.id, base.is_some(), &descriptor.id), |ui| {
        let mut actions = |ui: &mut Ui| {
            if let Some(parameter) = base {
                let held = inheritance_request.then_some(&mut inheritance_menu_open);
                let shown = inheritance_menu(ui, parameter.label(), parameter.inheritance(&node.base), held);
                if let Some(value) = shown.picked {
                    inheritance_picked = Some(value);
                }
                menu_closed |= shown.closed.is_some();
            }
            if driven {
                edit_clicked |= IconButton::new(IconSpec::svg(IconId::new("fx"))).label(tr("Edit function")).show(ui).clicked();
            }
            let button = IconButton::new(IconSpec::svg(IconId::new("more"))).label(actions_name.clone()).show(ui);
            let menu = Menu::new(actions_name.clone()).opened_by(&button.response, Trigger::Press);
            let menu = if hold_actions { menu.open(Bind::bound(&mut menu_open)) } else { menu };
            let shown = menu.show(ui, |ui, _| menu_rows(ui, &rows));
            if let Some(action) = shown.inner.flatten() {
                picked = Some(action);
            }
            menu_closed |= shown.output.closed.is_some();
        };
        if driven {
            let caption = |ui: &mut Ui| {
                let text = Text::new(super::caption::marked(&label, unsaved)).tone(craft_theme::variant::Tone::Accent);
                let _ = if unsaved { text.italic() } else { text }.show(ui);
            };
            super::caption::line(ui, caption, &mut actions);
        } else if base.is_some() {
            super::caption::line(ui, |ui| super::caption::caption(ui, &label, unsaved), &mut actions);
        } else {
            literal(app, ui, &mut actions);
        }
    });
    if request && menu_closed {
        app.hooks.parameter_menu = None;
    }
    if let Some(input) = bound {
        Row::new().show(ui, |ui, _| {
            Icon::new(IconSpec::svg(IconId::new("link"))).show(ui);
            Text::new(input.to_owned()).role(TypeRole::Caption).tone(craft_theme::variant::Tone::Accent).show(ui);
        });
    }

    if edit_clicked {
        edit(app, node, descriptor, base);
    }
    if let Some(action) = picked {
        run(app, node, descriptor, base, evaluated.as_ref(), action);
    }
    if let Some(mode) = inheritance_picked
        && let Some(parameter) = base
    {
        app.run("graph.node.base", json!({"id": node.id, "param": parameter.identifier(), "inheritance": mode}));
    }

    driven
}

/// Runs what a pick in the actions menu asks for.
fn run(app: &mut MaterialCraftApp, node: &Node, descriptor: &ParameterDescriptor, base: Option<BaseParameter>, evaluated: Option<&Value>, action: Action) {
    match action {
        Action::Empty | Action::Constant => {
            let constant = action == Action::Constant;
            let parameters = json!({
                "id": node.id, "param": descriptor.id, "base": base.is_some(), "mode": if constant { "constant" } else { "empty" },
                "value": constant.then_some(evaluated).flatten()
            });
            if app.run("graph.node.function", parameters).is_some() {
                edit(app, node, descriptor, base);
            }
        }
        Action::EditFunction => edit(app, node, descriptor, base),
        Action::EditInput => app.inspected_graph = Some(materialcraft_engine::GraphTarget::active(&app.session)),
        Action::Expose => super::ExposeParameterDialog::open(app, node.id, &descriptor.id, &descriptor.label, evaluated),
        Action::Bind(input) => {
            app.run("graph.node.bind", json!({"id": node.id, "param": descriptor.id, "base": base.is_some(), "input": input}));
        }
        Action::Reset => {
            app.run("graph.node.reset", json!({"id": node.id, "param": descriptor.id, "base": base.is_some()}));
        }
    }
}

fn edit(app: &mut MaterialCraftApp, node: &Node, descriptor: &ParameterDescriptor, base: Option<BaseParameter>) {
    if base.is_none()
        && let Some(input) = node.bindings.get(&descriptor.id)
        && app.run("graph.node.bind", json!({"id": node.id, "param": descriptor.id, "base": base.is_some(), "input": input})).is_none()
    {
        return;
    }

    app.run("graph.node.function.edit", json!({"id": node.id, "param": descriptor.id, "base": base.is_some()}));
}

/// The inheritance button of the parameter `parameter_label`, showing `current`, and its menu of the three modes.
/// `held` keeps the menu open while an automation request holds it.
pub(super) fn inheritance_menu(ui: &mut Ui, parameter_label: &str, current: ParameterInheritance, held: Option<&mut bool>) -> MenuPick<ParameterInheritance> {
    let modes = [
        (ParameterInheritance::RelativeToInput, "Relative to input"),
        (ParameterInheritance::RelativeToParent, "Relative to parent"),
        (ParameterInheritance::Absolute, "Absolute"),
    ];
    let mode = modes.iter().find(|(mode, _)| *mode == current).map_or("", |(_, label)| *label);
    let glyph = match current {
        ParameterInheritance::RelativeToInput => "sign-in",
        ParameterInheritance::RelativeToParent => "tree-structure",
        ParameterInheritance::Absolute => "equals",
    };
    let name = trf("{label} inheritance: {mode}", &[("label", &parameter_label), ("mode", &mode)]);
    let button = IconButton::new(IconSpec::svg(IconId::new(glyph))).label(name.clone()).tooltip(tr(mode)).show(ui);
    let entries: Vec<Entry<ParameterInheritance>> = modes.iter().map(|(value, label)| Entry::new(*value, tr(label)).checked(*value == current)).collect();
    let menu = Menu::new(name).values().opened_by(&button.response, Trigger::Press);
    let menu = if let Some(open) = held { menu.open(Bind::bound(open)) } else { menu };
    menu.pick(ui, &entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The actions in `rows` that are entries, with whether each is enabled.
    fn entries(rows: &[MenuRow<Action>]) -> Vec<(Action, bool)> {
        let mut found = Vec::new();
        for row in rows {
            match row {
                MenuRow::Entry(entry) => {
                    if let Some(value) = entry.value() {
                        found.push((value.clone(), entry.is_enabled()));
                    }
                }
                MenuRow::Submenu(_, inner) => found.extend(entries(inner)),
                _ => {}
            }
        }
        found
    }

    fn enabled(rows: &[MenuRow<Action>], action: &Action) -> Option<bool> {
        entries(rows).into_iter().find(|(found, _)| found == action).map(|(_, enabled)| enabled)
    }

    #[test]
    fn parameter_actions_offer_what_the_parameter_state_allows() {
        let mut app = crate::MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        let id = NodeId(app.run("graph.node.add", json!({"def": "blur"})).unwrap()["id"].as_u64().unwrap());
        let graph = app.session.graph().unwrap();
        let node = graph.node(id).unwrap().clone();
        let descriptor = ParameterDescriptor::for_node(&app.session.pkg, &node, "intensity").expect("a blur has an intensity");
        let value = descriptor.default.clone();

        // Undriven: the function rows and Reset, Expose, and no Bind without an exposed input of that type.
        let rows = actions(&node, &descriptor, None, Some(graph), None);
        assert_eq!(enabled(&rows, &Action::Empty), Some(true));
        assert_eq!(enabled(&rows, &Action::Constant), Some(true));
        assert_eq!(enabled(&rows, &Action::Expose), Some(true));
        assert_eq!(enabled(&rows, &Action::EditFunction), None);
        assert_eq!(enabled(&rows, &Action::EditInput), None);
        assert_eq!(enabled(&rows, &Action::Reset), Some(true));
        assert!(entries(&rows).iter().all(|(action, _)| !matches!(action, Action::Bind(_))));

        // Driven with no cooked value: nothing to capture.
        let mut driven = node.clone();
        driven.functions.insert(descriptor.id.clone(), FunctionGraph::default());
        let rows = actions(&driven, &descriptor, None, Some(graph), None);
        assert_eq!(enabled(&rows, &Action::EditFunction), Some(true));
        assert_eq!(enabled(&rows, &Action::Constant), Some(false));
        assert_eq!(enabled(&rows, &Action::Expose), Some(false));
        let rows = actions(&driven, &descriptor, None, Some(graph), Some(&value));
        assert_eq!(enabled(&rows, &Action::Constant), Some(true));

        // Bound, and Bind filtered by value type: an input of the parameter's type is offered, one of another is not.
        let mut graph = graph.clone();
        for (input, default) in [("same", value.clone()), ("other", Value::Bool(true))] {
            graph.exposed.push(serde_json::from_value(json!({"id": input, "label": input, "default": default})).expect("an exposed input"));
        }
        let mut bound = node.clone();
        bound.bindings.insert(descriptor.id.clone(), "same".to_owned());
        let rows = actions(&bound, &descriptor, None, Some(&graph), None);
        assert_eq!(enabled(&rows, &Action::EditInput), Some(true));
        assert_eq!(enabled(&rows, &Action::Bind("same".into())), Some(true));
        assert_eq!(enabled(&rows, &Action::Bind("other".into())), None);

        // A base parameter has neither Expose nor Bind.
        let base = BaseParameter::RandomSeed;
        let base_descriptor = ParameterDescriptor::base(base);
        let rows = actions(&node, &base_descriptor, Some(base), Some(&graph), None);
        assert_eq!(enabled(&rows, &Action::Expose), None);
        assert!(entries(&rows).iter().all(|(action, _)| !matches!(action, Action::Bind(_))));
    }
}
