use serde_json::Value;

/// Builds one edit command row named `label` (English, translated here) with its parameters.
pub(crate) fn row(command: &str, label: &str, params: Value) -> craft_menu::Node {
    craft_menu::Node::Item(craft_menu::Item::new(craft_keymap::CommandRef::with_params(command, params), crate::i18n::tr(label)))
}

/// Builds the selection edit rows in their established menu order.
pub(crate) fn selection_rows(params: Value) -> Vec<craft_menu::Node> {
    let mut rows = vec![
        row("edit.paste", "Paste", params.clone()),
        row("edit.pasteWithoutLinks", "Paste without link", params),
        row("edit.selectAll", "Select all", Value::Null),
        row("ui.graph.previousPin", "Previous pin", Value::Null),
        row("ui.graph.nextPin", "Next pin", Value::Null),
        craft_menu::Node::Separator,
    ];
    rows.extend(selected_rows());
    rows
}

/// Commands acting on the current selection, shared by canvas and node context menus.
pub(crate) fn selected_rows() -> impl Iterator<Item = craft_menu::Node> {
    let commands = [
        ("Copy selection", "edit.copy"),
        ("Delete selection", "edit.delete"),
        ("Delete and relink", "edit.deleteRelink"),
        ("Duplicate selection", "edit.duplicate"),
        ("Duplicate selection without link", "edit.duplicateWithoutLinks"),
        ("Select upstream nodes", "graph.selectUpstream"),
        ("Select downstream nodes", "graph.selectDownstream"),
        ("Disable selection", "graph.node.disable"),
    ];
    commands.into_iter().map(|(label, command)| row(command, label, Value::Null))
}
