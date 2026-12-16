use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::value::EditEvents;
use craft_ui::contract::{Props as _, Show as _, Sizing};
use egui::Ui;
use materialcraft_engine::core::Value;
use materialcraft_engine::nodes::ParameterDefinition;

/// A pattern node's parameter as the material panel shows a node parameter: its caption over its control, italic with
/// " *" while `unsaved`. The pattern, blending and filtering numbers pick from their named choices.
pub(super) fn show(
    app: &mut MaterialCraftApp,
    ui: &mut Ui,
    owner: materialcraft_engine::core::NodeId,
    node: u32,
    definition: &ParameterDefinition,
    value: &Value,
    unsaved: bool,
    actions: crate::properties::parameter::Actions<'_>,
) {
    let parameter = definition.id;
    let send = |app: &mut MaterialCraftApp, events: &EditEvents<Value>| {
        let _ = crate::edit_commit::send(
            app,
            events,
            "graph.pattern.edit",
            |v| serde_json::json!({"id":owner.0,"edit":materialcraft_engine::PatternEdit::Value{id:node,parameter:parameter.into(),value:Some(v.clone())},"merge":true}),
        );
    };
    let options: &[(i32, &str)] = match parameter {
        "patterntype" => &[
            (0, "None"),
            (1, "Input image"),
            (2, "Square"),
            (3, "Disc"),
            (4, "Paraboloid"),
            (5, "Bell"),
            (6, "Gaussian"),
            (7, "Thorn"),
            (8, "Pyramid"),
            (9, "Brick"),
            (10, "Gradation"),
            (11, "Waves"),
            (12, "Half bell"),
            (13, "Ridged bell"),
            (14, "Crescent"),
            (15, "Capsule"),
            (16, "Cone"),
            (17, "Hemisphere"),
            (18, "Offset gradation"),
        ],
        "blendingmode" => &[(0, "Add"), (1, "Blend"), (2, "Max")],
        "imagefiltering" => &[(0, "Bilinear with mipmaps"), (1, "Bilinear"), (2, "Nearest")],
        _ => {
            // The rows the material panel draws, the edits sent as pattern edits of the value's own type.
            let current = value.clone();
            let mut out = |app: &mut MaterialCraftApp, events: &EditEvents<serde_json::Value>| {
                send(app, &events.clone().map(|shown| current.coerce_json(&shown).unwrap_or_else(|| current.clone())));
            };
            crate::properties::parameter::param_row_with(app, ui, owner, definition, value.clone(), unsaved, &mut out, actions);
            return;
        }
    };
    if let Some(current) = value.as_i32() {
        crate::properties::caption::line(ui, |ui| crate::properties::caption::caption(ui, tr(definition.label), unsaved), actions);
        let entries: Vec<_> = options.iter().map(|(id, label)| craft_ui::contract::Entry::new(*id, tr(label))).collect();
        let response = craft_ui::pickers::Select::new(tr(definition.label).to_owned(), craft_ui::contract::Bind::given(current), &entries)
            .placeholder(tr("Custom"))
            .sizing(Sizing::FillWidth)
            .show(ui);
        send(app, &response.events.map(Value::Int));
    }
}
