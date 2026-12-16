use super::caption::marked;
use super::{input::input_editor, parameter::param_row, section};
use crate::{MaterialCraftApp, edit_commit, i18n::tr};
use craft_behavior::IconId;
use craft_theme::Srgba;
use craft_theme::variant::Tone;
use craft_ui::buttons::Button;
use craft_ui::choice::{Checkbox, Swatch, SwatchShape};
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::display::{Shade, Text};
use craft_ui::layout_components::{Row, Stack};
use craft_ui::notices::Notice;
use craft_ui::primitives::IconSpec;
use craft_ui::runtime::env::Env;
use craft_ui::style::{StyleCx, TypeRole};
use craft_ui::text::TextField;
use egui::Ui;
use materialcraft_engine::core::{BaseParameter, ExposedParameter, ParameterInheritance, Value};
use materialcraft_engine::nodes::ParameterDescriptor;
use serde_json::json;

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, node: &materialcraft_engine::core::Node) {
    let definition = materialcraft_engine::nodes::find(&node.def);

    // Header: label (renamable) and description
    let color = {
        let env = Env::of(ui);
        let cx = StyleCx::of_env(ui.ctx(), &env);
        cx.token_group::<crate::graph::node_colors::NodeColors>().header(&node.def)
    };
    let label = if node.label.is_empty() { crate::graph::node_label(node) } else { node.label.clone() };
    let events = Row::new()
        .show(ui, |ui, _| {
            let _ = Swatch::new(tr("Node colour"), Srgba::from(color)).shape(SwatchShape::Bar).read_only(true).show(ui);
            TextField::new(tr("Node label"), Bind::given(label.clone())).role(TypeRole::Heading).sizing(Sizing::FillWidth).show(ui).events.clone()
        })
        .inner
        .unwrap_or_default();
    let _ = edit_commit::send(app, &events, "graph.node.rename", |label| json!({"id": node.id.0, "label": label}));
    if let Some(definition) = definition
        && !definition.description.is_empty()
    {
        let _ = Text::new(definition.description.to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
    }
    if let Some(response) = app.session.cooked.nodes.get(&node.id)
        && let Some(entry) = &response.error
    {
        let _ = Notice::new(Tone::Bad, entry.to_string()).show(ui);
    }
    let saved = super::caption::saved_node(app, node.id).cloned();
    let base_unsaved = |parameter: BaseParameter| saved.as_ref().is_some_and(|saved| parameter.value(&saved.base) != parameter.value(&node.base));
    let title = marked(tr("Base parameters"), BaseParameter::ALL.into_iter().any(base_unsaved));
    section(ui, "base", &title, |ui| base_params(app, ui, node));
    crate::value_input_editor::show(app, ui, node);
    if node.def == "input_value"
        && let Some(descriptor) = ParameterDescriptor::for_node(&app.session.pkg, node, "default")
    {
        super::parameter_control::row(app, ui, node, &descriptor, None, |app, ui, actions| {
            super::caption::line(ui, |ui| super::caption::caption(ui, tr("Default value"), false), actions);
            crate::value_input_editor::default_value(app, ui, node);
        });
    }
    // A parameter has unsaved changes while its value differs from the one the saved package holds.
    let unsaved = |id: &str| saved.as_ref().is_some_and(|saved| saved.params.get(id) != node.params.get(id));
    if node.def == "graph_instance" {
        let any = saved.as_ref().is_some_and(|saved| saved.params != node.params);
        section(ui, "instance", &marked(tr("Instance parameters"), any), |ui| instance_params(app, ui, node));
        return;
    }

    let Some(definition) = definition else { return };

    if definition.params.is_empty() {
        return;
    }

    let any = definition.params.iter().any(|parameter| unsaved(parameter.id));
    section(ui, "specific", &marked(tr("Specific parameters"), any), |ui| {
        if node.def == "levels" {
            crate::levels_editor::show(app, ui, node);
        }
        for parameter in &definition.params {
            if node.def == "input_value" && parameter.id == "default" {
                continue;
            }

            let current = node.params.get(parameter.id).cloned().unwrap_or_else(|| parameter.default.clone());
            let changed = unsaved(parameter.id);
            if let Some(descriptor) = ParameterDescriptor::for_node(&app.session.pkg, node, parameter.id)
                && descriptor.supports_function
            {
                super::parameter_control::row(app, ui, node, &descriptor, None, |app, ui, actions| {
                    param_row(app, ui, node.id, parameter, current.clone(), changed, actions)
                });
            } else {
                param_row(app, ui, node.id, parameter, current, changed, &mut |_| {});
            }
        }
    });
}

fn base_params(app: &mut MaterialCraftApp, ui: &mut Ui, node: &materialcraft_engine::core::Node) {
    for parameter in BaseParameter::ALL {
        let descriptor = ParameterDescriptor::base(parameter);
        let driven = super::parameter_control::row(app, ui, node, &descriptor, Some(parameter), |_, _, _| {});
        let inheritance = parameter.inheritance(&node.base);
        ui.push_id(parameter, |ui| {
            if !driven && parameter == BaseParameter::OutputSize {
                size_control(app, ui, node);
            } else if !driven {
                let mut value = parameter.value(&node.base);
                let editable = inheritance == ParameterInheritance::Absolute || matches!(parameter, BaseParameter::PixelSize | BaseParameter::RandomSeed);
                if !editable && let Some(result) = app.session.cooked.nodes.get(&node.id) {
                    value = match parameter {
                        BaseParameter::Format => {
                            BaseParameter::Format.value(&materialcraft_engine::core::BaseParameters { format: result.base.format, ..Default::default() })
                        }
                        BaseParameter::PixelRatio => Value::Int(result.base.pixel_ratio),
                        BaseParameter::Tiling => Value::Int(i32::from(result.base.tiling[0]) | (i32::from(result.base.tiling[1]) << 1)),
                        _ => value,
                    };
                }

                let value = if descriptor.options.is_empty() { value } else { Value::Enum(value.as_i32().unwrap_or(0).max(0) as u32) };
                let input = ExposedParameter {
                    connectable: false,
                    description: String::new(),
                    editor: None,
                    clamp: false,
                    step: None,
                    id: descriptor.id.clone(),
                    label: if parameter == BaseParameter::RandomSeed { descriptor.label.clone() } else { tr("Value").into() },
                    group: String::new(),
                    default: descriptor.default,
                    min: descriptor.min,
                    max: descriptor.max,
                    options: descriptor.options,
                };
                // A stack, so the control fills the panel's width as production's does; a row would give it its content's.
                let _ = Stack::new().fill_width().enabled(editable).show(ui, |ui, _| {
                    input_editor(app, ui, &input, &value, false, &mut |_| {}, |app, events| {
                        let _ =
                            edit_commit::send(app, events, "graph.node.base", |value| json!({"id": node.id, "param": parameter.identifier(), "value": value}));
                    });
                });
                if parameter == BaseParameter::RandomSeed && Button::new(tr("New random seed")).icon(IconSpec::svg(IconId::new("shuffle"))).show(ui).clicked() {
                    let seed = (crate::now_ms() as u64 ^ node.id.0).wrapping_mul(2654435761) % 1000;
                    app.run("graph.node.base", json!({"id": node.id, "param": parameter.identifier(), "value": seed}));
                }
            }
        });
    }
}

fn size_control(app: &mut MaterialCraftApp, ui: &mut Ui, node: &materialcraft_engine::core::Node) {
    let key = (app.session.graph, node.id);
    let mut linked = app.size_links.get(&key).copied().unwrap_or(node.base.size[0] == node.base.size[1]);
    let toggled = Checkbox::new(Bind::given(linked)).label(tr("Link width and height")).show(ui).events;
    if let Some(&on) = toggled.value() {
        linked = on;
        app.size_links.insert(key, on);
    }

    let absolute = node.base.size_mode == materialcraft_engine::core::SizeMode::Absolute;
    for (axis, label) in [(0, "Width"), (1, "Height")] {
        let caption = if absolute {
            format!("{}: {} px", tr(label), 1u32 << node.base.size[axis].clamp(4, 13))
        } else {
            format!("{}: ×{}", tr(label), 2f32.powi(node.base.size[axis].clamp(-12, 12)))
        };
        let range = if absolute { 4.0..=13.0 } else { -12.0..=12.0 };
        let events = super::parameter::slider_row(ui, &caption, f64::from(node.base.size[axis]), range, 0);
        let _ = edit_commit::send(app, &events, "graph.node.base", |exponent| {
            let mut size = node.base.size;
            size[axis] = exponent.round() as i32;
            if linked {
                size[1 - axis] = size[axis];
            }

            json!({"id": node.id, "param": "outputsize", "value": size})
        });
    }
}

fn instance_params(app: &mut MaterialCraftApp, ui: &mut Ui, node: &materialcraft_engine::core::Node) {
    let Some((_, subgraph)) = materialcraft_engine::eval::instance_graph(&app.session.pkg, node) else {
        let _ = Text::new(tr("The instanced graph is missing")).tone(Tone::Bad).show(ui);
        return;
    };

    let exposed = subgraph.exposed.clone();
    if Button::new(tr("Open graph")).icon(IconSpec::svg(IconId::new("open"))).show(ui).clicked() {
        app.run("graph.select", json!({"ids": [node.id.0]}));
        let ctx = ui.ctx().clone();
        crate::menus::invoke(app, &ctx, "graph.node.edit");
        return;
    }

    if exposed.is_empty() {
        let _ = Text::new(tr("This graph exposes no inputs")).shade(Shade::Muted).show(ui);
    }

    let saved = super::caption::saved_node(app, node.id).map(|saved| saved.params.clone());
    for entry in exposed {
        let unsaved = saved.as_ref().is_some_and(|saved| saved.get(&entry.id) != node.params.get(&entry.id));
        let descriptor = ParameterDescriptor::for_node(&app.session.pkg, node, &entry.id);
        let current = node.params.get(&entry.id).unwrap_or_else(|| descriptor.as_ref().map_or(&entry.default, |descriptor| &descriptor.default)).clone();
        let literal = |app: &mut MaterialCraftApp, ui: &mut Ui, actions: super::parameter::Actions<'_>| {
            input_editor(app, ui, &entry, &current, unsaved, actions, |app, events| {
                let _ = edit_commit::send(app, events, "graph.node.param", |value| json!({"id": node.id.0, "param": entry.id, "value": value}));
            });
        };
        if let Some(descriptor) = descriptor
            && descriptor.supports_function
        {
            super::parameter_control::row(app, ui, node, &descriptor, None, literal);
        } else {
            literal(app, ui, &mut |_| {});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::input::install_decimal_point_runtime;
    use super::*;
    use egui_kittest::{
        Harness,
        kittest::{By, NodeT as _, Queryable},
    };
    use materialcraft_engine::core::NodeId;

    /// Guards each base enum showing its own value: a fresh node's Pixel ratio reads production's default, Stretch,
    /// whatever the dropdowns before it show.
    #[test]
    fn base_enums_show_their_own_values() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        let id = NodeId(app.run("graph.node.add", json!({"def": "curve"})).unwrap()["id"].as_u64().unwrap());
        let mut harness = Harness::builder()
            .with_size(egui::vec2(260.0, 900.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
            })
            .build_ui_state(
                move |ui, app: &mut MaterialCraftApp| {
                    let node = app.session.graph().unwrap().node(id).unwrap().clone();
                    base_params(app, ui, &node);
                },
                app,
            );
        harness.run();
        let shown: Vec<String> = harness.get_all(By::new().role(egui::accesskit::Role::ComboBox)).filter_map(|select| select.value()).collect();

        assert!(shown.iter().any(|value| value == "Stretch"), "the Pixel ratio select shows its default: {shown:?}");
        assert!(!shown.iter().any(|value| value == "Square"), "no select shows another parameter's value: {shown:?}");
    }

    /// Guards production's row layout: a parameter row's caption shows once (its row names it without a label of its
    /// own), every vector slider starts at the panel's edge whatever its caption's width, and a base enum's select
    /// fills the panel's width.
    #[test]
    fn parameter_rows_show_one_caption_and_line_up() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        app.session.graph_mut().unwrap().name = "Source".into();
        app.run("graph.node.add", json!({"def": "output"})).unwrap();
        for (id, label) in [("gap", "Gap"), ("middle", "Middle size")] {
            let input = json!({"id": id, "label": label, "default": {"t": "float2", "v": [0.5, 0.5]}, "editor": "slider"});
            app.run("graph.exposed.add", input).unwrap();
        }
        app.run("file.new", json!({"name": "Target", "template": "empty"})).unwrap();
        let instance = NodeId(app.run("graph.instance.add", json!({"document": 0, "graph": "Source"})).unwrap()["id"].as_u64().unwrap());
        let width = 420.0;
        let mut harness = Harness::builder()
            .with_size(egui::vec2(width, 1400.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
            })
            .build_ui_state(
                move |ui, app: &mut MaterialCraftApp| {
                    let node = app.session.graph().unwrap().node(instance).unwrap().clone();
                    base_params(app, ui, &node);
                    instance_params(app, ui, &node);
                },
                app,
            );
        harness.run();

        for label in ["Gap", "Middle size", "Output format"] {
            let shown = harness.get_all(By::new().label(label)).filter(|node| node.accesskit_node().role() == egui::accesskit::Role::Label).count();
            assert_eq!(shown, 1, "{label} shows one caption");
        }
        let starts: Vec<f32> = harness.get_all(By::new().role(egui::accesskit::Role::Slider).label("X")).map(|slider| slider.rect().left()).collect();
        assert!(starts.len() >= 2 && starts.iter().all(|start| (start - starts[0]).abs() < 0.5), "the vector sliders start in one column: {starts:?}");
        let select = harness.get_all(By::new().role(egui::accesskit::Role::ComboBox)).map(|select| select.rect().width()).fold(0.0, f32::max);
        assert!(select > width / 2.0, "a base enum's select fills the panel: {select}");
    }

    #[test]
    fn instance_properties_show_current_source_values_and_local_overrides() {
        // Keep rounding tolerance below the exposed float's default step of 0.01
        const DISPLAY_TOLERANCE: f64 = 1e-3;

        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        app.session.graph_mut().unwrap().name = "Source".into();
        app.run("graph.node.add", json!({"def": "output"})).unwrap();
        app.run("graph.exposed.add", json!({"id": "amount", "label": "Amount", "default": 0.25})).unwrap();
        app.run("graph.exposed.set", json!({"id": "amount", "value": 0.75})).unwrap();
        app.run("file.new", json!({"name": "Target", "template": "empty"})).unwrap();
        let instance = NodeId(app.run("graph.instance.add", json!({"document": 0, "graph": "Source"})).unwrap()["id"].as_u64().unwrap());
        let mut harness = Harness::builder().with_size(egui::vec2(420.0, 200.0)).with_context_setup(install_decimal_point_runtime).build_ui_state(
            move |ui, app: &mut MaterialCraftApp| {
                let node = app.session.graph().unwrap().node(instance).unwrap().clone();
                instance_params(app, ui, &node);
            },
            app,
        );
        let shown_amount = |harness: &Harness<'_, MaterialCraftApp>| {
            let field = harness.get(By::new().role(egui::accesskit::Role::SpinButton).label("Amount"));
            field.value().and_then(|text| text.parse::<f64>().ok())
        };

        harness.run();

        assert!((shown_amount(&harness).unwrap() - 0.75).abs() < DISPLAY_TOLERANCE);

        harness.state_mut().run("graph.node.param", json!({"id": instance, "param": "amount", "value": 0.5})).unwrap();
        harness.run();

        assert!((shown_amount(&harness).unwrap() - 0.5).abs() < DISPLAY_TOLERANCE);
    }

    /// The node properties of a fresh Blur in a harness.
    fn blur_harness() -> Harness<'static, MaterialCraftApp> {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        let id = NodeId(app.run("graph.node.add", json!({"def": "blur"})).unwrap()["id"].as_u64().unwrap());
        app.session.modified = false;

        Harness::builder().with_size(egui::vec2(320.0, 1200.0)).with_context_setup(install_decimal_point_runtime).build_ui_state(
            move |ui, app: &mut MaterialCraftApp| {
                let node = app.session.graph().unwrap().node(id).unwrap().clone();
                show(app, ui, &node);
            },
            app,
        )
    }

    /// Guards the review's parameter layout (#347): a parameter's caption sits above its control, and a slider's track
    /// lies left of its number on the same line.
    #[test]
    fn a_parameter_caption_sits_above_its_slider_and_the_track_left_of_its_number() {
        let mut harness = blur_harness();

        harness.run();

        let caption =
            harness.get_all(By::new().label("Intensity")).find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label).expect("caption").rect();
        let track = harness.get_all(By::new().role(egui::accesskit::Role::Slider).label("Intensity")).next().expect("slider").rect();
        let number = harness.get_all(By::new().role(egui::accesskit::Role::SpinButton).label("Intensity")).next().expect("number").rect();
        assert!(caption.bottom() <= track.top() + 0.5, "the caption {caption:?} sits above the slider {track:?}");
        assert!(track.right() <= number.left() + 0.5, "the track {track:?} lies left of the number {number:?}");
        assert!((track.center().y - number.center().y).abs() < 4.0, "the track and the number share a line: {track:?} {number:?}");
    }

    /// A stored `f32` is a number of hundredths when it is the nearest `f32` to one, so 0.1 and 0.3 show two decimals as
    /// 0.5 does, and a value with a third decimal does not.
    #[test]
    fn single_precision_values_count_in_hundredths() {
        use crate::value_editor::in_hundredths;
        for hundredths in [0.0_f32, 0.1, 0.3, 0.5, 0.75, 1.0, 12.34] {
            assert!(in_hundredths(f64::from(hundredths)), "{hundredths}");
        }
        for other in [0.125_f32, 0.001, 0.333, 1.005] {
            assert!(!in_hundredths(f64::from(other)), "{other}");
        }
    }

    /// Guards the review's decimals (#347): a slider's number keeps the zeros of its step, as 0.4.1's did ("3.0", not "3").
    #[test]
    fn a_parameter_slider_shows_the_decimals_of_its_step() {
        let mut harness = blur_harness();
        harness.run();
        let id = harness.state().session.graph().unwrap().nodes.last().map(|node| node.id).unwrap();

        harness.state_mut().run("graph.node.param", json!({"id": id.0, "param": "intensity", "value": 3.0})).unwrap();
        harness.run();

        let number = harness.get_all(By::new().role(egui::accesskit::Role::SpinButton).label("Intensity")).next().expect("number");
        let text = number.value().unwrap_or_default();
        assert!(text.split_once('.').is_some_and(|(_, decimals)| !decimals.is_empty()), "the number shows its decimals: {text}");
    }

    /// Guards the review's unsaved marks (#347): an edited parameter's caption and its section title end with " *"
    /// until the package is saved.
    #[test]
    fn an_edited_parameter_shows_the_unsaved_mark_until_a_save() {
        let mut harness = blur_harness();
        harness.run();

        let shows = |harness: &Harness<'_, MaterialCraftApp>, label: &str| harness.query_all(By::new().label(label)).next().is_some();
        assert!(!shows(&harness, "Intensity *"), "a saved value carries no mark");

        let id =
            harness.state().session.selection.first().copied().or_else(|| harness.state().session.graph().unwrap().nodes.last().map(|node| node.id)).unwrap();
        harness.state_mut().run("graph.node.param", json!({"id": id.0, "param": "intensity", "value": 3.0})).unwrap();
        harness.run();

        assert!(shows(&harness, "Intensity *"), "the edited parameter is marked");
        assert!(shows(&harness, "Specific parameters *") || shows(&harness, "SPECIFIC PARAMETERS *"), "and so is its section");

        harness.state_mut().session.modified = false;
        harness.run();

        assert!(!shows(&harness, "Intensity *"), "a save clears the mark");
    }
}
