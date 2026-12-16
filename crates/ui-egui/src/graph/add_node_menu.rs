/// Builds command rows for the supplied node entries in catalog order.
pub(crate) fn rows(
    command: &'static str,
    entries: impl IntoIterator<Item = (&'static str, &'static str, &'static str)>,
    params: impl Fn(&str) -> serde_json::Value,
) -> Vec<craft_menu::Node> {
    let mut rows = Vec::new();
    let mut previous_category = None;
    for (id, label, category) in entries {
        if previous_category.is_some_and(|previous| previous != category) {
            rows.push(craft_menu::Node::Separator);
        }
        previous_category = Some(category);
        rows.push(craft_menu::Node::Item(craft_menu::Item::new(craft_keymap::CommandRef::with_params(command, params(id)), crate::i18n::tr(label))));
    }
    rows
}

/// An Add node row's icon, as the graph toolbars show the node: an atomic node's (`def`), a Function operation's
/// (`operation`) or an FX-Map node's (`kind`). Rows of nodes the toolbars do not list, and other rows, have none.
pub(crate) fn node_icon(item: &craft_menu::Item) -> Option<craft_behavior::IconId> {
    let param = |name: &str| item.command.params.get(name).and_then(serde_json::Value::as_str);
    if let Some(def) = param("def") {
        return super::toolbar::ATOMIC_QUICK.iter().copied().flatten().find(|(id, _)| *id == def).map(|(_, icon)| craft_behavior::IconId::new(icon));
    }
    if let Some(operation) = param("operation") {
        return Some(craft_behavior::IconId::new(crate::function::library::operation_icon(operation)));
    }
    let kind = materialcraft_engine::core::PatternNodeKind::ALL.into_iter().find(|kind| Some(kind.native_id()) == param("kind"))?;
    Some(crate::pattern::kind::icon(kind))
}
