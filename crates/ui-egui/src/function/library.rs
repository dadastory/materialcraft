pub(crate) use super::function_library_drag::FunctionLibraryDrag;
use crate::MaterialCraftApp;
use materialcraft_engine::FunctionEdit;

/// Add `entry` to the open Function canvas, after its last node
pub(crate) fn add(app: &mut MaterialCraftApp, entry: &FunctionLibraryDrag) {
    if let Some(mut editor) = app.function_editor.take() {
        let at = editor.current(app).map_or([0.0; 2], |graph| [graph.nodes.len() as f32 * 140.0, 0.0]);
        insert(app, &mut editor, entry, at);
        app.function_editor = Some(editor);
    }
}

/// What a quick function node's toolbar button shows: short text (a value's "F1", an operator's "+") or an icon.
#[derive(Clone, Copy, Debug)]
pub(crate) enum QuickFace {
    Text(&'static str),
    Icon(&'static str),
}

use QuickFace::{Icon, Text};

/// The common function nodes on the canvas toolbar, in groups: (operation, what the button shows), as 0.4.1's: icons
/// where one fits, short text where the node is a value or an operator.
pub(crate) const QUICK: &[&[(&str, QuickFace)]] = &[
    &[
        ("const_float1", Text("F1")),
        ("const_float2", Text("F2")),
        ("const_float3", Text("F3")),
        ("const_float4", Text("F4")),
        ("const_int1", Text("I1")),
        ("const_bool", Text("B")),
    ],
    &[("get_float1", Text("$1")), ("get_float2", Text("$2")), ("get_float3", Text("$3")), ("get_float4", Text("$4"))],
    &[("vector2", Text("V2")), ("vector3", Text("V3")), ("vector4", Text("V4")), ("swizzle1", Icon("shuffle"))],
    &[("add", Text("+")), ("sub", Text("\u{2212}")), ("mul", Text("\u{d7}")), ("div", Text("\u{f7}")), ("mulscalar", Text("k\u{d7}")), ("dot", Text("\u{b7}"))],
    &[("lerp", Icon("adjustments")), ("min", Icon("arrow_down")), ("max", Icon("arrow_up")), ("abs", Text("|x|"))],
    &[("ifelse", Icon("split")), ("sequence", Icon("list_numbered"))],
    &[("samplecol", Icon("eyedropper")), ("samplelum", Icon("sampler")), ("passthrough", Icon("dot-outline"))],
];

/// Add `operation` right of the one selected node, wired from it when the new node has an input;
/// in the middle of the view otherwise
pub(crate) fn add_near_selection(app: &mut MaterialCraftApp, operation: &str) {
    let Some(mut editor) = app.function_editor.take() else { return };
    let source = match editor.selection.as_slice() {
        [id] => editor.current(app).and_then(|graph| graph.node(*id)).map(|node| (node.id, node.pos)),
        _ => None,
    };
    let at = source.map_or_else(
        || {
            let center = editor.view.center;
            [center.x as f32 - crate::graph::NODE_W * 0.5, center.y as f32 - 40.0]
        },
        |(_, position)| [position[0] + 180.0, position[1]],
    );
    let before = editor.selection.clone();
    editor.edit(app, FunctionEdit::Add { operation: operation.into(), at, snap: app.ui.prefs.snap_to_grid }, false);
    if let Some((from, _)) = source
        && let Some(&id) = editor.selection.first().filter(|_| editor.selection != before)
        && editor.current(app).and_then(|graph| graph.node(id)).is_some_and(|node| !node.inputs.is_empty())
    {
        editor.edit(app, FunctionEdit::Connect { from, to: id, input: 0 }, false);
        editor.selection = vec![id];
    }
    app.function_editor = Some(editor);
}

/// The native operations accepted by the open Function canvas.
pub(crate) fn available_operations(app: &MaterialCraftApp) -> Vec<&'static str> {
    app.function_editor
        .as_ref()
        .and_then(|editor| editor.command_target())
        .map(|target| target.available_operations(&app.session).map(|definition| definition.id).collect())
        .unwrap_or_default()
}

pub(crate) fn insert(app: &mut MaterialCraftApp, editor: &mut super::FunctionEditor, entry: &FunctionLibraryDrag, at: [f32; 2]) {
    match entry {
        FunctionLibraryDrag::Operation(operation) => {
            editor.edit(app, FunctionEdit::Add { operation: operation.clone(), at, snap: app.ui.prefs.snap_to_grid }, false)
        }
        FunctionLibraryDrag::Instance { package, graph } => {
            let Some(target) = editor.command_target() else { return };
            if let Some(result) = app.run(
                "library.function.add",
                serde_json::json!({
                    "package": package, "graph": graph, "function": target, "at": at, "snapToGrid": app.ui.prefs.snap_to_grid,
                }),
            ) && let Some(id) = result.get("id").and_then(serde_json::Value::as_u64).and_then(|id| u32::try_from(id).ok())
            {
                editor.selection = vec![id];
                editor.selected_wires = craft_behavior::Selection::default();
                editor.inspected_node = Some(id);
            }
        }
    }
}

/// The icon of a native function operation, in its toolbar button, its Add node menu row and wherever else it shows:
/// its own where the icon set has one that fits, else its family's, so every operation has one.
pub(crate) fn operation_icon(operation: &str) -> &'static str {
    match operation {
        "const_bool" => "toggle_right",
        "const_string" => "text",
        "swizzle1" | "swizzle2" | "swizzle3" | "swizzle4" | "iswizzle1" | "iswizzle2" | "iswizzle3" | "iswizzle4" => "shuffle",
        "set" => "pencil",
        "isdefined" => "check",
        "samplelum" => "sampler",
        "samplecol" => "eyedropper",
        "add" => "plus",
        "sub" | "neg" => "minus",
        "mul" => "close",
        "mulscalar" => "scaling",
        "div" => "slash",
        "dot" => "target",
        "and" => "link",
        "or" => "split_cross",
        "not" => "ban",
        "eq" => "equals",
        "noteq" => "x_circle",
        "gt" | "gteq" => "chevron_right",
        "lr" | "lreq" => "chevron_left",
        "cos" | "sin" | "tan" | "atan2" => "wave-sine",
        "cartesian" => "compass",
        "lerp" => "adjustments",
        "min" => "arrow_down",
        "max" => "arrow_up",
        "rand" => "dice-five",
        "sequence" => "list_numbered",
        "ifelse" => "split",
        "while" => "refresh",
        "passthrough" => "dot-outline",
        _ => match materialcraft_engine::nodes::function::definition(operation).map(|definition| definition.category) {
            Some("Constant") => "hash",
            Some("Vector") => "vector-three",
            Some("Variables") => "eye",
            Some("Cast") => "swap_horizontal",
            Some("Operator") => "math-operations",
            _ => "function",
        },
    }
}
