use super::{input::input_editor, section};
use crate::edit_commit;
use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::{EditEvent, IconId, Selection};
use craft_ui::buttons::IconButton;
use craft_ui::contract::{
    ActivateOn, Bind, CollectionEvent, Entry, FieldLayout, ItemCx, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
};
use craft_ui::display::{Shade, Text};
use craft_ui::form::Field;
use craft_ui::layout_components::Row;
use craft_ui::list::{List, ListRow};
use craft_ui::pickers::Select;
use craft_ui::primitives::IconSpec;
use craft_ui::style::TypeRole;
use craft_ui::text::TextField;
use egui::Ui;
use materialcraft_engine::GraphTarget;
use materialcraft_engine::core::{ExposedParameter, Graph, MAX_SIZE_LOG2, MIN_SIZE_LOG2, NodeId, OutputFormat, ParameterInheritance, Value};
use serde_json::{Value as JsonValue, json};

/// The command parameters for `target`: every graph command carries the document and graph it edits.
fn params(target: GraphTarget, mut parameters: JsonValue) -> JsonValue {
    parameters["document"] = json!(target.document);
    parameters["graph"] = json!(target.graph);
    parameters
}

/// What the inspector reads of a graph, copied once per pass so the controls can take the app mutably without
/// cloning the graph's nodes.
struct Snapshot {
    size: [u32; 2],
    seed: f64,
    seed_mode: ParameterInheritance,
    format: OutputFormat,
    /// The exposed inputs in first-appearance group order, each with its current value.
    exposed: Vec<(ExposedParameter, Value)>,
    presets: Vec<String>,
    outputs: Vec<(NodeId, String)>,
    /// Each image input's identifier and the resource bound to it.
    images: Vec<(String, Option<String>)>,
}

impl Snapshot {
    fn of(graph: &Graph) -> Snapshot {
        let mut groups: Vec<&str> = Vec::new();
        for exposed in &graph.exposed {
            if !groups.contains(&exposed.group.as_str()) {
                groups.push(&exposed.group);
            }
        }
        let exposed = groups
            .iter()
            .flat_map(|group| graph.exposed.iter().filter(move |exposed| exposed.group == *group))
            .map(|exposed| (exposed.clone(), graph.input_value(&exposed.id).cloned().unwrap_or_else(|| exposed.default.clone())))
            .collect();
        let outputs = graph
            .nodes
            .iter()
            .filter(|node| node.def == "output")
            .map(|node| {
                let usage = node.params.get("usage").and_then(Value::as_i32).unwrap_or(0) as u32;
                let label =
                    format!("{} | {}", materialcraft_engine::core::ComponentUsage::from_index(usage).label, materialcraft_engine::eval::identifier(node));
                (node.id, label)
            })
            .collect();
        let images = materialcraft_engine::material_cmds::image_inputs(graph)
            .iter()
            .map(|input| (input.identifier.clone(), graph.input_images.get(&input.identifier).cloned()))
            .collect();
        Snapshot {
            size: graph.size,
            seed: graph.seed as f64,
            seed_mode: graph.seed_mode,
            format: graph.format,
            exposed,
            presets: graph.presets.iter().map(|preset| preset.name.clone()).collect(),
            outputs,
            images,
        }
    }
}

/// The inspector of a graph: attributes, and for a material graph its base parameters, and for the active one its
/// inputs, input previews and outputs.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, target: GraphTarget) {
    super::graph_attributes::show(app, ui, target);
    let Ok(graph) = target.get(&app.session) else {
        let _ = Text::new(tr("No graph is open")).show(ui);
        return;
    };
    if graph.function.is_some() {
        return;
    }

    let snapshot = Snapshot::of(graph);
    let name = graph.name.clone();
    base_parameters(app, ui, target, &snapshot);
    if target != GraphTarget::active(&app.session) {
        return;
    }

    // An input has unsaved changes while its value differs from the one the saved package's graph holds.
    let saved: Vec<(String, Value)> = app
        .session
        .saved_package()
        .and_then(|saved| saved.graphs.get(app.session.graph))
        .filter(|saved| saved.name == name)
        .map(|saved| Snapshot::of(saved).exposed.into_iter().map(|(exposed, value)| (exposed.id, value)).collect())
        .unwrap_or_default();
    let unsaved = |exposed: &ExposedParameter, current: &Value| saved.iter().any(|(id, value)| *id == exposed.id && value != current);
    let any = snapshot.exposed.iter().any(|(exposed, current)| unsaved(exposed, current));
    section(ui, "graph-inputs", &super::caption::marked(tr("Input parameters"), any), |ui| {
        if snapshot.exposed.is_empty() {
            let _ = Text::new(tr("Right-click a node parameter > Expose as graph input")).shade(Shade::Muted).show(ui);
        } else {
            presets_bar(app, ui, target, &snapshot);
        }
        let mut last_group: Option<&str> = None;
        for (exposed, current) in &snapshot.exposed {
            if last_group != Some(exposed.group.as_str()) && !exposed.group.is_empty() {
                let _ = Text::new(exposed.group.clone()).role(TypeRole::SectionCaption).shade(Shade::Muted).show(ui);
            }
            last_group = Some(exposed.group.as_str());
            // Delete ends the caption line, so the control takes the panel's width as every other row's does.
            let mut delete = false;
            let mut actions = |ui: &mut Ui| delete |= IconButton::new(IconId::new("close")).label(tr("Delete input")).show(ui).clicked();
            input_editor(app, ui, exposed, current, unsaved(exposed, current), &mut actions, |app, events| {
                let _ = edit_commit::send(app, events, "graph.exposed.set", |value| {
                    params(target, json!({"id": exposed.id, "value": serde_json::to_value(value).unwrap_or(JsonValue::Null)}))
                });
            });
            if delete {
                app.run("graph.exposed.delete", params(target, json!({"id": exposed.id})));
            }
        }
    });

    input_previews(app, ui, target, &snapshot);

    let shown = app.session.view2d.node;
    section(ui, "graph-outputs", tr("Outputs"), |ui| {
        let order: Vec<usize> = (0..snapshot.outputs.len()).collect();
        let selection = snapshot.outputs.iter().position(|(node, _)| Some(*node) == shown).map_or_else(Selection::default, Selection::single);
        let mut item =
            |index: &usize, _cx: &mut ItemCx<'_, '_, usize>| ListRow::new(snapshot.outputs[*index].1.clone()).icon(IconSpec::svg(IconId::new("sign-out")));
        // The Properties panel scrolls, so the list takes its rows' height (16.3).
        let response = List::new(tr("Outputs"))
            .natural_height(true)
            .select(SelectMode::Single)
            .selection(Bind::given(selection))
            .activate(ActivateOn::Click)
            .show_items(ui, &craft_behavior::keyed(order.as_slice(), |index| *index), &mut item);
        for event in response.events {
            if let CollectionEvent::Activate(index) = event
                && let Some((node, _)) = snapshot.outputs.get(index)
            {
                app.run("view.2d", json!({"node": node.0}));
            }
        }
    });
}

/// Width, height, output format and random seed.
fn base_parameters(app: &mut MaterialCraftApp, ui: &mut Ui, target: GraphTarget, graph: &Snapshot) {
    let size = graph.size;
    let seed = graph.seed;
    let formats = [(OutputFormat::U8, "u8"), (OutputFormat::U16, "u16"), (OutputFormat::F16, "f16"), (OutputFormat::F32, "f32")];
    let entries: Vec<Entry<&'static str>> = formats.iter().map(|(format, key)| Entry::new(*key, tr(format.label()).to_owned())).collect();
    let current = formats.iter().find(|(format, _)| *format == graph.format).map_or("u8", |(_, key)| *key);
    section(ui, "graph-base", tr("Base parameters"), |ui| {
        for (axis, label) in [(0usize, "Width"), (1, "Height")] {
            // A size read from a file may lie past the slider's end; it shows at the end
            let exponent = size[axis].min(MAX_SIZE_LOG2);
            let caption = format!("{}  {} px", tr(label), 1u32 << exponent);
            let range = f64::from(MIN_SIZE_LOG2)..=f64::from(MAX_SIZE_LOG2);
            let events = super::parameter::slider_row(ui, &caption, f64::from(exponent), range, 0);
            let _ = edit_commit::send(app, &events, "graph.size", |value| {
                let mut edited = size;
                edited[axis] = value.round() as u32;
                params(target, json!({"log2": edited}))
            });
        }
        super::caption::caption(ui, tr("Output format"), false);
        let events = Select::new(tr("Output format"), Bind::given(current), &entries).sizing(Sizing::FillWidth).show(ui).events;
        let _ = edit_commit::send(app, &events, "graph.format", |format| params(target, json!({"format": format})));
        // The inheritance menu ends the caption line, as a node parameter's actions do.
        let mut picked = None;
        super::caption::line(
            ui,
            |ui| super::caption::caption(ui, tr("Random seed"), false),
            |ui| {
                if let Some(mode) = super::parameter_control::inheritance_menu(ui, tr("Random seed"), graph.seed_mode, None).picked {
                    picked = Some(mode);
                }
            },
        );
        if let Some(mode) = picked {
            app.run("graph.seed", params(target, json!({"inheritance": mode})));
        }
        let events = super::parameter::slider(tr("Random seed"), seed, 0.0..=1000.0, 0).show(ui).edit.events;
        let _ = edit_commit::send(app, &events, "graph.seed", |value| params(target, json!({"seed": value.round() as i64})));
    });
}

/// Preview images of the graph's input nodes: a bitmap resource, or (desktop) an image file such as a mesh map baked in TextureCraft
fn input_previews(app: &mut MaterialCraftApp, ui: &mut Ui, target: GraphTarget, graph: &Snapshot) {
    if graph.images.is_empty() {
        return;
    }
    let resources: Vec<String> = app.session.pkg.resources.iter().map(|resource| resource.name.clone()).collect();
    let mut entries: Vec<Entry<Option<String>>> = vec![Entry::new(None, tr("None").to_owned())];
    entries.extend(resources.iter().map(|name| Entry::new(Some(name.clone()), name.clone())));
    section(ui, "graph-input-images", tr("Input previews"), |ui| {
        for (id, bound) in &graph.images {
            let _ = Field::new(id.clone()).layout(FieldLayout::Above).id_salt(id).show(ui, |ui, _| {
                Row::new().show(ui, |ui, _| {
                    let events = Select::new(id.clone(), Bind::given(bound.clone()), &entries).sizing(Sizing::FillWidth).show(ui).events;
                    for event in events.iter() {
                        if let EditEvent::Set { after, .. } | EditEvent::Commit { after, .. } = event {
                            match after {
                                Some(resource) => app.run("graph.input.bind", params(target, json!({"identifier": id, "resource": resource}))),
                                None => app.run("graph.input.unbind", params(target, json!({"identifier": id}))),
                            };
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if IconButton::new(IconId::new("folder_open")).label(tr("Pick an image file (a mesh map baked in TextureCraft)")).show(ui).clicked() {
                        let request = craft_host::PickRequest::open("import").filter("Images", materialcraft_engine::formats::IMAGE_EXTENSIONS);
                        let then = crate::native_dialogs::Then::BindInput(json!({"identifier": id}), crate::native_dialogs::GraphRef::active(app));
                        crate::native_dialogs::ask(app, request, then);
                    }
                });
            });
        }
    });
}

/// Presets: apply one, save the current inputs under a name, delete one
fn presets_bar(app: &mut MaterialCraftApp, ui: &mut Ui, target: GraphTarget, graph: &Snapshot) {
    let entries: Vec<Entry<Option<usize>>> = graph.presets.iter().enumerate().map(|(index, name)| Entry::new(Some(index), name.clone())).collect();
    Row::new().show(ui, |ui, _| {
        let placeholder = if entries.is_empty() { tr("No presets yet") } else { tr("Presets") };
        let events = Select::new(tr("Presets"), Bind::given(None), &entries).placeholder(placeholder).enabled(!entries.is_empty()).show(ui).events;
        for event in events.iter() {
            if let EditEvent::Set { after, .. } | EditEvent::Commit { after, .. } = event
                && let Some(name) = after.and_then(|index| graph.presets.get(index))
            {
                app.run("graph.preset.apply", params(target, json!({"name": name})));
            }
        }
        let _ = TextField::new(tr("Preset name"), Bind::bound(&mut app.preset_name)).placeholder(tr("Preset name")).show(ui);
        let named = !app.preset_name.trim().is_empty();
        if IconButton::new(IconId::new("save")).label(tr("Save preset")).enabled(named).show(ui).clicked() {
            app.run("graph.preset.save", params(target, json!({"name": app.preset_name})));
        }
        if IconButton::new(IconId::new("close")).label(tr("Delete preset")).enabled(named).show(ui).clicked() {
            app.run("graph.preset.delete", params(target, json!({"name": app.preset_name})));
        }
    });
}
