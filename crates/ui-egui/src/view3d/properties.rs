//! The 3D view in the Properties panel: the material model and its parameters, the lights, the
//! camera, the environment or the renderer, whichever was last asked for from the view

use std::ops::RangeInclusive;

use craft_behavior::value::EditEvents;
use craft_behavior::{IconId, Value as BoundValue};
use craft_color_ui::ui::{ColorPopover, PickedColor};
use craft_theme::Srgba;
use craft_ui::buttons::{Button, IconButton};
use craft_ui::choice::{Checkbox, Segmented, SegmentedLayout};
use craft_ui::contract::{Bind, Entry, FieldLayout, LabelKind, Props as _, Show as _, ShowContainer as _, SideLabel, Sizing};
use craft_ui::display::{Icon, Shade, Text};
use craft_ui::form::{Field, SliderField, SliderFieldLayout};
use craft_ui::layout_components::{Row, Stack};
use craft_ui::pickers::Select;
use craft_ui::primitives::IconSpec;
use craft_ui::style::TypeRole;
use craft_ui::text::NumberField;
use egui::Ui;
use materialcraft_engine::View3d;
use materialcraft_engine::geom::view::{
    Background, HeightTechnique, MaterialParameter, MaterialValue, MeshInfo, PARAMETERS, ParameterKind, PointLight, Projection, Shader,
};
use materialcraft_engine::image::{linear_to_srgb, srgb_to_linear};
use materialcraft_engine::view_cmds::ENVIRONMENTS;
use serde_json::{Value, json};

use super::Subject;
use crate::MaterialCraftApp;
use crate::i18n::{tr, trf};
use crate::properties::section;

/// The most repeats a tiling slider reaches; typing or a command goes further
const TILING_SLIDER_LIMIT: f32 = 16.0;
const SUBJECTS: [Subject; 5] = [Subject::Material, Subject::Lights, Subject::Camera, Subject::Environment, Subject::Renderer];

/// The panel's title while it shows a part of the 3D view
pub(crate) fn title(app: &MaterialCraftApp) -> Option<String> {
    Some(format!("{} - {}", tr(super::inspected(app)?.label()), tr("Properties")))
}

/// Draw the inspected part of the 3D view. Returns false when the panel shows something else
pub(crate) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) -> bool {
    let Some(subject) = super::inspected(app) else { return false };

    // The graphs' Properties container, so the panel keeps one inset whatever it shows; the dock tab names the subject.
    crate::properties::inspect(app, ui, ("view3d", subject.label()), |app, ui| {
        header(app, ui, subject);
        match subject {
            Subject::Material => material(app, ui),
            Subject::Lights => lights(app, ui),
            Subject::Camera => camera(app, ui),
            Subject::Environment => environment(app, ui),
            Subject::Renderer => renderer(app, ui),
        }
    });
    true
}

/// The parts of the 3D view to switch between, and a button that gives the panel back to the graph
fn header(app: &mut MaterialCraftApp, ui: &mut Ui, subject: Subject) {
    let entries: Vec<Entry<Subject>> = SUBJECTS.iter().map(|&part| Entry::new(part, tr(part.label()))).collect();
    let mut picked = subject;
    // The switcher stands in the page's column, where it wraps to the panel's width (in a row it keeps one line and
    // widens every row below); the back button follows it
    let _ = Segmented::new(tr("3D view part"), Bind::bound(&mut picked), &entries).layout(SegmentedLayout::Wrap).show(ui);
    let back = IconButton::new(IconId::new("close")).label(tr("Back to the selection's properties")).show(ui).clicked();
    if picked != subject {
        super::inspect(app, picked);
    }
    if back {
        app.view3d.inspected = None;
    }
}

/// Sends a control's edits as `view.3d` commands, `params` building each from the edited value. Only what the user
/// edited is sent: a value shown again (a colour through its sRGB round trip) is no edit and renders nothing.
fn send<T>(app: &mut MaterialCraftApp, events: &EditEvents<T>, params: impl Fn(&T) -> Value) {
    let _ = crate::edit_commit::send(app, events, "view.3d", params);
}

/// Sends a control's edits of the one `view.3d` setting `parameter`
fn set<T: serde::Serialize>(app: &mut MaterialCraftApp, parameter: &str, events: &EditEvents<T>) {
    send(app, events, |value| json!({parameter: value}));
}

/// A check box and its edits
fn checkbox(ui: &mut Ui, label: &'static str, on: bool, enabled: bool) -> EditEvents<bool> {
    Checkbox::new(Bind::given(on)).label(tr(label)).enabled(enabled).show(ui).events
}

/// A slider over `track` with its number, and its edits; typing may reach `typed`. Rows of whole numbers have
/// `decimals` 0.
fn slider(
    ui: &mut Ui,
    label: &'static str,
    value: f32,
    track: RangeInclusive<f32>,
    typed: Option<RangeInclusive<f32>>,
    decimals: usize,
    enabled: bool,
) -> EditEvents<f32> {
    let field = || {
        let mut field = SliderField::new(tr(label), Bind::given(f64::from(value)), f64::from(*track.start())..=f64::from(*track.end()))
            .typed_decimals(decimals)
            .enabled(enabled)
            .layout(SliderFieldLayout::Inline);
        if decimals == 0 {
            field = field.step(1.0);
        }
        if let Some(typed) = typed.clone() {
            field = field.typed_range(f64::from(*typed.start())..=f64::from(*typed.end()));
        }
        field
    };
    // The caption over the line, the track and then the number on it.
    Field::new(tr(label))
        .layout(FieldLayout::Above)
        .enabled(enabled)
        .show(ui, |ui, _| field().show(ui).edit.events)
        .inner
        .unwrap_or_default()
        .map(move |shown| if decimals == 0 { shown.round() as f32 } else { shown as f32 })
}

/// A repeat count: the track stops at `TILING_SLIDER_LIMIT` (or the value when higher) and typing reaches the engine's limit
fn repeats(ui: &mut Ui, label: &'static str, value: f32) -> EditEvents<f32> {
    slider(ui, label, value, *View3d::REPEATS.start()..=TILING_SLIDER_LIMIT.max(value), Some(View3d::REPEATS), 2, true)
}

/// A colour well for a linear colour, and its edits as linear colours
fn color_row(ui: &mut Ui, label: &'static str, color: [f32; 3], enabled: bool) -> EditEvents<[f32; 3]> {
    let [r, g, b] = color.map(linear_to_srgb);
    Field::new(tr(label))
        .layout(FieldLayout::Above)
        .enabled(enabled)
        .show(ui, |ui, _| ColorPopover::new(tr(label), Bind::given(PickedColor::rgb(Srgba::rgb(r, g, b)))).show(ui).events)
        .inner
        .unwrap_or_default()
        .map(|picked| picked.color.to_rgb_array().map(srgb_to_linear))
}

/// A labelled number field dragged `speed` per point, and its edits
fn number_row(ui: &mut Ui, label: &'static str, value: f32, range: RangeInclusive<f32>, speed: f32, enabled: bool) -> EditEvents<f32> {
    Field::new(tr(label))
        .layout(FieldLayout::Above)
        .enabled(enabled)
        .show(ui, |ui, _| {
            NumberField::named(tr(label), Bind::given(value))
                .enabled(enabled)
                .range(f64::from(*range.start())..=f64::from(*range.end()))
                .scrub_step(f64::from(speed))
                .commit_decimals(3)
                .show(ui)
                .edit
                .events
        })
        .inner
        .unwrap_or_default()
}

/// A drop-down over `entries`, and its picks. `placeholder` shows while the value is no entry
fn choice<T: BoundValue>(ui: &mut Ui, label: &'static str, current: &T, entries: Vec<Entry<T>>, placeholder: Option<String>, enabled: bool) -> EditEvents<T> {
    Field::new(tr(label))
        .layout(FieldLayout::Above)
        .enabled(enabled)
        .show(ui, |ui, _| {
            let mut select = Select::new(tr(label), Bind::given(current.clone()), &entries).enabled(enabled).sizing(Sizing::FillWidth);
            if let Some(placeholder) = placeholder.clone() {
                select = select.placeholder(placeholder);
            }
            select.show(ui).events
        })
        .inner
        .unwrap_or_default()
}

fn camera(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let view = app.session.view3d.clone();

    section(ui, "view3d-camera", tr("Camera"), |ui| {
        set(app, "focalLength", &slider(ui, "Focal Length (mm)", view.focal_length, View3d::FOCAL_LENGTH, None, 2, true));
        let projections = Projection::ALL.iter().map(|&projection| Entry::new(projection, tr(projection.label()))).collect();
        set(app, "projection", &choice(ui, "Projection", &view.projection, projections, None, true).map(|projection| projection.id()));
        let backgrounds = Background::ALL.iter().map(|&background| Entry::new(background, tr(background.label()))).collect();
        set(app, "background", &choice(ui, "Background Type", &view.background, backgrounds, None, true).map(|background| background.id()));
        set(app, "backgroundColor", &color_row(ui, "Background Color", view.background_color, view.background == Background::Color));
    });

    section(ui, "view3d-resolution", tr("Render resolution"), |ui| {
        set(app, "overrideResolution", &checkbox(ui, "Override Render Resolution", view.override_resolution, true));
        set(app, "viewportResolution", &checkbox(ui, "Use viewport resolution", view.viewport_resolution, view.override_resolution));
        let sides = (View3d::MIN_RENDER_SIDE as f32)..=(View3d::MAX_RENDER_SIDE as f32);
        let editable = view.override_resolution && !view.viewport_resolution;
        let [width, height] = view.render_resolution;
        let widths = number_row(ui, "Render width", width as f32, sides.clone(), 4.0, editable);
        send(app, &widths, |width| json!({"renderResolution": [width.round() as u32, height]}));
        let heights = number_row(ui, "Render height", height as f32, sides, 4.0, editable);
        send(app, &heights, |height| json!({"renderResolution": [width, height.round() as u32]}));
        let scales = View3d::RENDER_SCALES.iter().map(|&scale| Entry::new(scale, trf("{scale} %", &[("scale", &scale)]))).collect();
        set(app, "renderScale", &choice(ui, "Render resolution scale", &view.render_scale, scales, None, view.override_resolution));
    });

    section(ui, "view3d-clip", tr("Clip planes"), |ui| {
        set(app, "autoClip", &checkbox(ui, "Automatic Clip Planes", view.auto_clip, true));
        set(app, "nearClip", &number_row(ui, "Near Clip Plane", view.near_clip, View3d::CLIP, 0.5, !view.auto_clip));
        set(app, "farClip", &number_row(ui, "Far Clip Plane", view.far_clip, View3d::CLIP, 5.0, !view.auto_clip));
    });
}

fn lights(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let view = app.session.view3d.clone();

    section(ui, "view3d-ambient", tr("Ambient Light"), |ui| {
        send(app, &checkbox(ui, "Enabled", view.ambient.enabled, true), |enabled| json!({"ambient": {"enabled": enabled}}));
        send(app, &color_row(ui, "Color", view.ambient.color, true), |color| json!({"ambient": {"color": color}}));
    });

    for (light, parameter, title) in [(view.lights[0], "light1", "Point Light 1"), (view.lights[1], "light2", "Point Light 2")] {
        section(ui, parameter, tr(title), |ui| point_light(app, ui, parameter, &light));
    }
}

/// The controls of one point light; `parameter` is its name in `view.3d`
fn point_light(app: &mut MaterialCraftApp, ui: &mut Ui, parameter: &str, light: &PointLight) {
    send(app, &checkbox(ui, "Enabled", light.enabled, true), |enabled| json!({parameter: {"enabled": enabled}}));
    send(app, &color_row(ui, "Color", light.color, true), |color| json!({parameter: {"color": color}}));

    let numbers = [
        ("Intensity", "intensity", light.intensity, 0.0..=PointLight::MAX_INTENSITY, 2),
        ("Angle around the scene", "yaw", light.yaw, 0.0..=360.0, 0),
        ("Angle above the horizon", "pitch", light.pitch, -89.0..=89.0, 0),
        ("Distance", "distance", light.distance, PointLight::DISTANCE, 2),
    ];
    for (label, field, value, range, decimals) in numbers {
        send(app, &slider(ui, label, value, range, None, decimals, true), |value| json!({parameter: {field: value}}));
    }
}

fn environment(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let view = app.session.view3d.clone();

    section(ui, "view3d-environment", tr("Environment"), |ui| {
        set(app, "envEnabled", &checkbox(ui, "Enabled", view.env_enabled, true));
        set(app, "exposure", &slider(ui, "Exposure", view.exposure, View3d::EXPOSURE, None, 2, true));
        set(app, "envRotation", &slider(ui, "Rotation Angle", view.env_rotation, 0.0..=360.0, None, 0, true));
        let images = ENVIRONMENTS.iter().map(|(id, label)| Entry::new((*id).to_string(), tr(label))).collect();
        set(app, "environment", &choice(ui, "Environment image", &view.environment, images, Some(view.environment.clone()), true));
    });
}

fn renderer(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let view = app.session.view3d.clone();

    section(ui, "view3d-renderer", tr("Renderer"), |ui| {
        let samples = slider(ui, "Samples per pixel side", view.samples as f32, 1.0..=View3d::MAX_SAMPLES as f32, None, 0, true);
        set(app, "samples", &samples.map(|samples| samples as u32));
        let rays = slider(ui, "Ambient occlusion rays", view.ambient_occlusion as f32, 0.0..=View3d::MAX_AMBIENT_OCCLUSION as f32, None, 0, true);
        set(app, "ambientOcclusion", &rays.map(|rays| rays as u32));
        set(app, "shadows", &checkbox(ui, "Shadows", view.shadows, true));
        set(app, "transparency", &checkbox(ui, "Transparency (alpha)", view.transparency, true));
        set(app, "displacement", &checkbox(ui, "Raise the mesh by the height output", view.displacement, true));
    });
}

fn material(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let view = app.session.view3d.clone();

    let shaders = Shader::ALL.iter().map(|&shader| Entry::new(shader, tr(shader.label()))).collect();
    set(app, "shader", &choice(ui, "Shader", &view.shader, shaders, None, true).map(|shader| shader.id()));
    if view.shader == Shader::MeshInfo {
        let shown = MeshInfo::ALL.iter().map(|&shown| Entry::new(shown, tr(shown.label()))).collect();
        set(app, "meshInfo", &choice(ui, "Shown on the mesh", &view.mesh_info, shown, None, true).map(|shown| shown.id()));
    }
    if view.shader.shows_height() {
        let techniques = HeightTechnique::ALL.iter().map(|&technique| Entry::new(technique, tr(technique.label()))).collect();
        set(app, "technique", &choice(ui, "Height technique", &view.technique, techniques, None, true).map(|technique| technique.id()));
    }
    if view.uses("geometryNormal") {
        set(app, "normalYFlip", &checkbox(ui, "Flip normal map Y (DirectX)", view.normal_y_flip, true));
    }

    section(ui, "view3d-uvs", tr("UVs"), |ui| {
        set(app, "tiling", &repeats(ui, "Tiling", view.tiling));
        set(app, "physicalSize", &checkbox(ui, "Enable physical size from graph", view.physical_size, true));
        let [across, down] = view.uv_scale;
        send(app, &repeats(ui, "UV scale U", across), |across_now| json!({"uvScale": [across_now, down]}));
        send(app, &repeats(ui, "UV scale V", down), |down_now| json!({"uvScale": [across, down_now]}));
    });

    // The assigned outputs, by usage: a parameter with one shows where its image comes from
    let assigned: Vec<&str> = app.session.material_outputs().into_iter().map(|(usage, _)| usage).collect();
    let listed: Vec<&MaterialParameter> = PARAMETERS.iter().filter(|parameter| parameter.applies_to(view.shader)).collect();
    let groups: Vec<&str> = listed.iter().map(|parameter| parameter.group).fold(Vec::new(), |mut groups, name| {
        if !groups.contains(&name) {
            groups.push(name);
        }
        groups
    });

    for name in groups {
        section(ui, &format!("view3d-material-{name}"), tr(name), |ui| {
            for parameter in listed.iter().filter(|parameter| parameter.group == name) {
                let from_graph = parameter.usage.is_some_and(|usage| assigned.contains(&usage));
                parameter_row(app, ui, &view, parameter, from_graph);
            }
            if name == "Height" {
                set(app, "heightScale", &slider(ui, "Height scale", view.height_scale, View3d::HEIGHT_SCALE, None, 3, true));
                set(app, "heightLevel", &slider(ui, "Height level", view.height_level, 0.0..=1.0, None, 2, true));
                set(app, "tessellation", &slider(ui, "Tessellation", view.tessellation, View3d::TESSELLATION, None, 0, true));
            }
        });
    }

    if listed.is_empty() {
        let _ = Text::new(tr("This shader has no parameters")).shade(Shade::Muted).show(ui);
    }
    Row::new().show(ui, |ui, _| {
        if Button::new(tr("Reset Common Parameters")).show(ui).clicked() {
            app.run("view.3d.resetMaterial", json!({"common": true}));
        }
        if Button::new(tr("Reset Material")).show(ui).clicked() {
            app.run("view.3d.resetMaterial", json!({}));
            app.run("view.3d.clear", json!({}));
        }
    });
}

/// One material parameter: a check box that switches it on and its control. One fed by a graph
/// output shows that in place of the control, since the image replaces the value
fn parameter_row(app: &mut MaterialCraftApp, ui: &mut Ui, view: &View3d, parameter: &MaterialParameter, from_graph: bool) {
    let enabled = !view.disabled.contains(parameter.id);
    let value = view.value(parameter.id).unwrap_or_else(|| parameter.kind.default());
    let name = trf("Use {group} {label}", &[("group", &tr(parameter.group)), ("label", &tr(parameter.label))]);

    let mut switched = EditEvents::default();
    let mut changed = EditEvents::default();
    // Production's row: the check box at the start, the control filling the rest.
    Row::new().show(ui, |ui, _| {
        Field::new(name.clone()).side(SideLabel::new().kind(LabelKind::Hidden)).sizing(Sizing::Content).show(ui, |ui, _| {
            switched = Checkbox::new(Bind::given(enabled)).tooltip(tr("Use this parameter; off reads as if the material had none")).show(ui).events;
        });
        Stack::new().fill_width().show(ui, |ui, _| {
            if !parameter.rendered {
                let _ = Text::new(tr("Stored with the state; this renderer does not show it")).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            }
            if from_graph {
                Field::new(tr(parameter.label)).enabled(enabled).show(ui, |ui, _| {
                    let _ = Icon::new(IconSpec::svg(IconId::new("flow-arrow"))).show(ui);
                    let _ = Text::new(tr("Graph output")).shade(Shade::Muted).show(ui);
                });
            } else {
                changed = parameter_control(ui, parameter, value, enabled);
            }
        });
    });
    send(app, &switched, |on| json!({"channels": {parameter.id: on}}));
    send(app, &changed, |value| json!({"material": {parameter.id: value}}));
}

/// The control of a material parameter, and its edits
fn parameter_control(ui: &mut Ui, parameter: &MaterialParameter, value: MaterialValue, enabled: bool) -> EditEvents<MaterialValue> {
    match (parameter.kind, value) {
        (ParameterKind::Slider { min, max, .. }, MaterialValue::Number(number)) => {
            slider(ui, parameter.label, number, min..=max, None, 2, enabled).map(MaterialValue::Number)
        }
        (ParameterKind::Level { .. }, MaterialValue::Number(number)) => {
            slider(ui, parameter.label, number, 0.0..=1.0, None, 2, enabled).map(MaterialValue::Number)
        }
        (ParameterKind::Color { .. }, MaterialValue::Color(color)) => color_row(ui, parameter.label, color, enabled).map(MaterialValue::Color),
        (ParameterKind::Toggle { .. }, MaterialValue::Toggle(on)) => checkbox(ui, parameter.label, on, enabled).map(MaterialValue::Toggle),
        _ => EditEvents::default(),
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    use super::Subject;
    use crate::{MaterialCraftApp, UiState};

    /// The 3D view's Camera page lays out inside the window: its part switcher, values and dropdown labels all show, each
    /// caption above its control.
    #[test]
    fn the_camera_page_fits_its_panel_and_labels_its_dropdowns() {
        let size = egui::vec2(1440.0, 900.0);
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
        crate::view3d::inspect(&mut app, Subject::Camera);
        let mut harness = Harness::builder().with_size(size).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
            app
        });
        harness.run_steps(6);
        for label in ["Renderer", "Focal Length (mm)", "Near Clip Plane", "Far Clip Plane", "Render width"] {
            for node in harness.query_all_by_label(label) {
                assert!(node.rect().max.x <= size.x, "{label} ends inside the window: {:?}", node.rect());
            }
        }
        // A dropdown's caption is painted above it (review on #347), so the box starts at the panel's edge with the
        // sliders, not past a caption beside it.
        let left = harness.query_all_by_label("Focal Length (mm)").map(|node| node.rect().min.x).fold(f32::INFINITY, f32::min);
        for label in ["Projection", "Background Type"] {
            let dropdown = harness.get_by_label(label).rect();
            assert!((dropdown.min.x - left).abs() < 2.0, "{label} starts at the panel's edge under its caption: {dropdown:?} from {left}");
        }
    }
}
