//! The editor of one exposed graph input's value: a framework control per value type. The control's edit events go
//! to the caller's `send`, which decides the command, the commit-only route or the draft they reach.

use super::parameter::{from_picked, to_picked};
use craft_behavior::value::EditEvents;
use craft_color_ui::ui::ColorPopover;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::form::{FieldDecimals, SliderField, SliderFieldLayout};
use craft_ui::layout_components::Stack;
use craft_ui::pickers::Select;
use craft_ui::runtime::env::Label;
use craft_ui::text::NumberField;
use egui::Ui;
use materialcraft_engine::core::{ExposedParameter, ParameterEditor, Value};
use std::ops::RangeInclusive;

/// The captions of a vector's components, in index order.
const AXES: [&str; 4] = ["X", "Y", "Z", "W"];

/// One control per exposed input value under its caption, italic with a trailing " *" while `unsaved`, with `actions`
/// at the caption line's end; its edits, as whole values, go to `send` once when there are any. The description is the
/// tooltip of the whole editor.
pub(super) fn input_editor(
    app: &mut crate::MaterialCraftApp,
    ui: &mut Ui,
    exposed: &ExposedParameter,
    current: &Value,
    unsaved: bool,
    actions: super::parameter::Actions<'_>,
    send: impl FnOnce(&mut crate::MaterialCraftApp, &EditEvents<Value>),
) {
    let label = Label::from(if exposed.label.is_empty() { exposed.id.clone() } else { exposed.label.clone() });
    let stack = Stack::new().id_salt(exposed.id.as_str()).fill_width();
    let stack = if exposed.description.is_empty() { stack } else { stack.tooltip(exposed.description.clone()) };
    let events = stack
        .show(ui, |ui, _| {
            // A check box names itself beside its box; every other control has the caption over it. The check box's label
            // is its accessible name too, so it carries no unsaved mark.
            if let Value::Bool(value) = current {
                let line = super::caption::line(ui, |ui| Checkbox::new(Bind::given(*value)).label(label.clone()).show(ui).events, &mut *actions);
                return line.unwrap_or_default().map(Value::Bool);
            }
            super::caption::line(ui, |ui| super::caption::caption(ui, label.as_str(), unsaved), &mut *actions);
            edit(ui, exposed, current, &label)
        })
        .inner
        .unwrap_or_default();
    if !events.is_empty() {
        send(app, &events);
    }
}

fn edit(ui: &mut Ui, exposed: &ExposedParameter, current: &Value, label: &Label) -> EditEvents<Value> {
    if exposed.editor() == ParameterEditor::Input {
        return numeric_fields(ui, exposed, current);
    }

    if exposed.editor() == ParameterEditor::Color
        && let Some(value) = current.as_vec4().filter(|_| matches!(current, Value::Float3(_) | Value::Float4(_)))
    {
        let events = ColorPopover::new(label.clone(), Bind::given(to_picked([value[0], value[1], value[2], 1.0]))).wide().show(ui).events;
        let four = matches!(current, Value::Float4(_));
        return events.map(|picked| {
            let [r, g, b] = from_picked(&picked);
            if four { Value::Float4([r, g, b, value[3]]) } else { Value::Float3([r, g, b]) }
        });
    }

    match current {
        Value::Float(value) => {
            slider(exposed, label.as_str(), f64::from(*value)).layout(SliderFieldLayout::Inline).show(ui).edit.events.map(|shown| Value::Float(shown as f32))
        }
        Value::Int(value) => slider(exposed, label.as_str(), f64::from(*value))
            .layout(SliderFieldLayout::Inline)
            .show(ui)
            .edit
            .events
            .map(|shown| Value::Int(shown.round() as i32)),
        Value::Bool(value) => Checkbox::new(Bind::given(*value)).label(label.clone()).show(ui).events.map(Value::Bool),
        Value::Enum(selected) => {
            // The options are the input author's words, shown as they are.
            let entries: Vec<Entry<u32>> = exposed.options.iter().enumerate().map(|(index, option)| Entry::new(index as u32, option.clone())).collect();
            Select::new(label.clone(), Bind::given(*selected), &entries).sizing(Sizing::FillWidth).show(ui).events.map(Value::Enum)
        }
        Value::Color(color) => {
            let color = *color;
            let events = ColorPopover::new(label.clone(), Bind::given(to_picked(color))).wide().show(ui).events;
            events.map(|picked| {
                let [r, g, b] = from_picked(&picked);
                Value::Color([r, g, b, color[3]])
            })
        }
        other => numeric_fields(ui, exposed, other),
    }
}

/// The track and typed range of a number: the limits the input author set, with a limit that is not a number
/// replaced by `0.0` or `1.0` (the framework asserts finite bounds). With clamp off the track widens to hold the
/// value and typing is unbounded, as the field's own range holds typed values.
fn ranges(exposed: &ExposedParameter, value: f64) -> (RangeInclusive<f64>, Option<RangeInclusive<f64>>) {
    let finite = |limit: f32, fallback: f64| if limit.is_finite() { f64::from(limit) } else { fallback };
    let (min, max) = (finite(exposed.min, 0.0), finite(exposed.max, 1.0));
    if exposed.clamp {
        return (min..=max, None);
    }
    // Reversed limits are ordered here so that widening keeps a track.
    let (low, high) = (min.min(max), min.max(max));
    (low.min(value)..=high.max(value), Some(f64::NEG_INFINITY..=f64::INFINITY))
}

/// The input's step as the decimal it was written as: an `f32` step widened as is reads 0.1 as 0.100000001490116, and
/// the field would show nine decimals for it.
fn step_of(exposed: &ExposedParameter) -> f64 {
    let step = exposed.step();
    step.to_string().parse().unwrap_or(f64::from(step))
}

/// A slider field named `name` for one number of `exposed`, moving and snapping typed values by its step.
// No `typed_decimals`: it stops typed values snapping to the step, and the step is the grid typed values land on.
fn slider<'a>(exposed: &ExposedParameter, name: &str, value: f64) -> SliderField<'a> {
    let (track, typed) = ranges(exposed, value);
    // The field shows the step's decimals, zeros included ("1.0" for a step of 0.1), as 0.4.1's sliders did.
    let field = SliderField::new(name.to_owned(), Bind::given(value), track).step(step_of(exposed)).field_decimals(FieldDecimals::Step);
    match typed {
        Some(typed) => field.typed_range(typed),
        None => field,
    }
}

/// The numbers of `value` and whether they are integers; `None` for a value that is not a number or a vector of them.
fn split(value: &Value) -> Option<(Vec<f64>, bool)> {
    let floats = |values: &[f32]| Some((values.iter().map(|&number| f64::from(number)).collect(), false));
    let ints = |values: &[i32]| Some((values.iter().map(|&number| f64::from(number)).collect(), true));
    match value {
        Value::Float(number) => floats(&[*number]),
        Value::Float2(values) => floats(values),
        Value::Float3(values) => floats(values),
        Value::Float4(values) | Value::Color(values) => floats(values),
        Value::Int(number) => ints(&[*number]),
        Value::Int2(values) => ints(values),
        Value::Int3(values) => ints(values),
        Value::Int4(values) => ints(values),
        _ => None,
    }
}

/// One field per number of `value`, each edit carrying the whole value; a value that is no number goes to the
/// function value editor.
fn numeric_fields(ui: &mut Ui, exposed: &ExposedParameter, value: &Value) -> EditEvents<Value> {
    let Some((numbers, integer)) = split(value) else { return crate::value_editor::show(ui, value) };
    let names: &[&'static str] = if numbers.len() == 1 { &["Value"] } else { &AXES[..numbers.len()] };
    let mut events = EditEvents::new();
    for (index, (number, name)) in numbers.into_iter().zip(names.iter().copied()).enumerate() {
        events.extend(number_field(ui, exposed, name, number, integer).map(|typed| crate::value_editor::with_component(value, index, typed)));
    }
    events
}

/// A number field named `name`, or a slider field when the input's editor is a slider. A vector's component slider
/// spans the row as every other slider of the panel does, named by its axis.
fn number_field(ui: &mut Ui, exposed: &ExposedParameter, name: &'static str, number: f64, integer: bool) -> EditEvents<f64> {
    if exposed.editor() == ParameterEditor::Slider {
        return slider(exposed, name, number).layout(SliderFieldLayout::Inline).show(ui).edit.events;
    }
    let (track, _) = ranges(exposed, number);
    let field = NumberField::new(name, Bind::given(Some(number)));
    let field = if integer { field.scrub_step(step_of(exposed)).fixed_decimals(0).commit_decimals(0) } else { field.step(step_of(exposed)) };
    // The range holds typed values only when the input clamps.
    let field = if exposed.clamp { field.range(track) } else { field };
    field.show(ui).edit.events.map(|typed| typed.unwrap_or(number))
}

/// Pins number formatting to `en-US` for `build_ui_state` harnesses, which keep this input across passes.
#[cfg(test)]
pub(super) fn install_decimal_point_runtime(ctx: &egui::Context) {
    crate::MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");

    let (i18n, problems) = craft_i18n::I18n::from_owned(std::iter::empty(), &[]);
    assert!(problems.is_empty(), "{problems:?}");
    i18n.set_format(craft_i18n::Format::from_tag("en-US"));
    let info = craft_host::AppInfo { id: "materialcraft", name: "MaterialCraft", version: materialcraft_engine::VERSION };
    let host = std::sync::Arc::new(craft_host::Host::builder(info).i18n(std::sync::Arc::new(i18n)).build());

    craft_ui::shell::embed::before_input(ctx, |_| {
        let mut input = craft_ui::runtime::frame::FrameInput::new(craft_ui::runtime::env::RootEnv::default());
        input.host = Some(host);
        input
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MaterialCraftApp, state::UiState};
    use egui_kittest::{
        Harness,
        kittest::{By, NodeT as _, Queryable},
    };
    use serde_json::json;

    /// An app to send edits through, and the value the editor shows.
    struct State {
        app: MaterialCraftApp,
        value: Value,
    }

    #[test]
    fn exposed_sliders_apply_step_and_allow_values_outside_soft_limits() {
        for (clamp, expected) in [(false, 1.5), (true, 1.0)] {
            let input: ExposedParameter = serde_json::from_value(json!({
                "id": "amount", "label": "Amount", "default": {"t": "float", "v": 0.5},
                "min": 0.0, "max": 1.0, "step": 0.25, "clamp": clamp
            }))
            .unwrap();
            let state = State { app: MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()), value: Value::Float(0.5) };
            let mut harness = Harness::builder().with_step_dt(1.0 / 60.0).with_context_setup(install_decimal_point_runtime).build_ui_state(
                |ui, state: &mut State| {
                    let State { app, value } = state;
                    let shown = value.clone();
                    input_editor(app, ui, &input, &shown, false, &mut |_| {}, |_, events| {
                        for event in events.iter() {
                            event.apply(value);
                        }
                    });
                },
                state,
            );

            harness.run();

            let field = harness
                .get_all(By::new().label("Amount"))
                .find(|node| matches!(node.accesskit_node().role(), egui::accesskit::Role::TextInput | egui::accesskit::Role::SpinButton))
                .expect("the slider's number field");
            field.click();
            harness.run();
            harness.key_combination_modifiers(egui::Modifiers::COMMAND, &[egui::Key::A]);
            harness.event(egui::Event::Text("1.38".into()));
            harness.key_press(egui::Key::Enter);
            harness.run();

            assert_eq!(harness.state().value, Value::Float(expected), "clamp={clamp}");
        }
    }

    #[test]
    fn a_tenth_step_shows_one_decimal_in_a_vector_slider() {
        let input: ExposedParameter = serde_json::from_value(json!({
            "id": "size", "label": "Pixel size", "default": {"t": "float2", "v": [1.0, 1.0]},
            "min": 0.0, "max": 2.0, "step": 0.1, "editor": "slider"
        }))
        .unwrap();
        let state = State { app: MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default()), value: Value::Float2([1.0, 1.0]) };
        let mut harness = Harness::builder().with_context_setup(install_decimal_point_runtime).build_ui_state(
            |ui, state: &mut State| {
                let State { app, value } = state;
                let shown = value.clone();
                input_editor(app, ui, &input, &shown, false, &mut |_| {}, |_, _| {});
            },
            state,
        );

        harness.run();

        let shown: Vec<String> =
            harness.get_all(By::new().label("X")).filter_map(|node| node.accesskit_node().value().map(|value| value.to_string())).collect();
        assert!(shown.iter().any(|value| value == "1.0"), "the X field shows 1.0 for a step of 0.1: {shown:?}");
    }
}
