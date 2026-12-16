//! The strip of buttons under the 3D view's menus: the scene browser, the tools, what lights and
//! raises the mesh, and the helpers drawn over it

use std::ops::RangeInclusive;

use craft_behavior::IconId;
use craft_ui::bars::{Bar, BarKind};
use craft_ui::buttons::IconButton;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, BodyCx, Props as _, Remember as _, Show as _, ShowContainer as _};
use craft_ui::display::Divider;
use craft_ui::form::SliderField;
use craft_ui::popover::Popover;
use egui::Ui;
use materialcraft_engine::View3d;
use materialcraft_engine::geom::view::Background;
use serde_json::json;

use super::{Subject, Tool};
use crate::MaterialCraftApp;
use crate::i18n::tr;

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    // A narrow view wraps the strip onto a second row instead of growing past its panel
    let _ = Bar::new(tr("3D view tools"), BarKind::Tool).wrap().show(ui, |ui, body| {
        let browser = app.view3d.scene_browser;
        if button(ui, "tree-view", "Scene browser", browser).1 {
            app.view3d.scene_browser = !browser;
        }
        tool(app, ui, "mouse_pointer_2", "Select: click the mesh (Shift+click with any tool)", Tool::Select);
        tool(app, ui, "video-camera", "Camera: drag to orbit, pan and zoom", Tool::Camera);
        tool(app, ui, "lightbulb", "Light: drag to move the first point light, which switches it on", Tool::Light);
        Divider::vertical().show(ui);

        let view = app.session.view3d.clone();
        let environment_shown = view.background == Background::Environment;
        if button(ui, "globe-hemisphere-west", "Show the environment behind the mesh", environment_shown).1 {
            let background = if environment_shown { Background::default() } else { Background::Environment };
            app.run("view.3d", json!({"background": background.id()}));
        }
        if button(ui, "adjustments", "Renderer settings", false).1 {
            super::inspect(app, Subject::Renderer);
        }
        setting(app, ui, "sun-horizon", "The point lights cast shadows", "shadows", view.shadows);
        displacement(app, ui, body, &view);
        Divider::vertical().show(ui);

        let hidden = app.view3d.display_tools_hidden;
        if button(ui, "eye", "Display settings", !hidden).1 {
            app.view3d.display_tools_hidden = !hidden;
        }
        if !hidden {
            setting(app, ui, "grid_small", "Grid", "grid", view.show_grid);
            setting(app, ui, "list_numbered", "Scene stats", "sceneStats", view.scene_stats);
            setting(app, ui, "vector-three", "Axis", "axis", view.show_axis);
            setting(app, ui, "cube-transparent", "Backface culling", "backfaceCulling", view.backface_culling);
            setting(app, ui, "bounding-box", "Bounding box", "boundingBox", view.bounding_box);
            setting(app, ui, "move", "Vertex tangent space", "vertexTangentSpace", view.vertex_tangent_space);
            setting(app, ui, "pentagon", "Wireframe", "wireframe", view.wireframe);
            setting(app, ui, "lightbulb-filament", "Light", "lightHelpers", view.light_helpers);
        }
    });
}

/// An icon button whose label and tooltip are `tooltip`; the response and whether it was clicked
fn button(ui: &mut Ui, icon: &'static str, tooltip: &'static str, on: bool) -> (egui::Response, bool) {
    let output = IconButton::new(IconId::new(icon)).label(tr(tooltip)).tooltip(tr(tooltip)).selected(on).show(ui);
    (output.response, output.clicks > 0)
}

/// A button that makes `tool` the one dragging uses
fn tool(app: &mut MaterialCraftApp, ui: &mut Ui, icon: &'static str, tooltip: &'static str, tool: Tool) {
    if button(ui, icon, tooltip, app.view3d.tool == tool).1 {
        app.view3d.tool = tool;
    }
}

/// A toggle button for one boolean `view.3d` setting
fn setting(app: &mut MaterialCraftApp, ui: &mut Ui, icon: &'static str, tooltip: &'static str, parameter: &str, on: bool) {
    if button(ui, icon, tooltip, on).1 {
        app.run("view.3d", json!({parameter: !on}));
    }
}

fn wide(range: RangeInclusive<f32>) -> RangeInclusive<f64> {
    f64::from(*range.start())..=f64::from(*range.end())
}

/// The button that opens the displacement sliders: how far the height output raises the mesh,
/// which height stays on the surface and how finely the mesh is subdivided
fn displacement(app: &mut MaterialCraftApp, ui: &mut Ui, body: &mut BodyCx<'_>, view: &View3d) {
    let (response, clicked) = button(ui, "mountains", "Displacement", view.displacement);
    let mut open = *body.memory_at::<bool>("displacement");
    if clicked {
        open = true;
    }
    let _ = Popover::new(tr("Displacement"), Bind::bound(&mut open)).opened_by(&response).show(ui, |ui, _| {
        let raise = Checkbox::new(Bind::given(view.displacement)).label(tr("Raise the mesh by the height output")).show(ui);
        if let Some(&enabled) = raise.events.value() {
            app.run("view.3d", json!({"displacement": enabled}));
        }
        let scale = SliderField::new(tr("Height scale"), Bind::given(f64::from(view.height_scale)), wide(View3d::HEIGHT_SCALE)).typed_decimals(3).show(ui);
        if let Some(&value) = scale.events.value() {
            app.run("view.3d", json!({"heightScale": value as f32}));
        }
        let level = SliderField::new(tr("Height level"), Bind::given(f64::from(view.height_level)), 0.0..=1.0).typed_decimals(2).show(ui);
        if let Some(&value) = level.events.value() {
            app.run("view.3d", json!({"heightLevel": value as f32}));
        }
        let tessellation =
            SliderField::new(tr("Tessellation"), Bind::given(f64::from(view.tessellation)), wide(View3d::TESSELLATION)).step(1.0).typed_decimals(0).show(ui);
        if let Some(&value) = tessellation.events.value() {
            app.run("view.3d", json!({"tessellation": value.round() as f32}));
        }
    });
    *body.memory_at::<bool>("displacement") = open;
}
