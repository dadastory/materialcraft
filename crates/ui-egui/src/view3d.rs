//! The 3D view: the assigned material channels on a mesh, rendered by `materialcraft-render`.
//! A menu bar (Scene, Materials, Lights, Camera, Environment, Display, Renderer), a strip of tool
//! and display buttons, the picture with its helpers drawn over it, and a bar with the channels,
//! the color space and the scene. The parts of the view (material, lights, camera, environment,
//! renderer) open in the Properties panel.
//!
//! Dragging orbits the camera, the middle button pans, the wheel and the right button zoom; see
//! [`navigation`] for the rest. The picture is kept up to date by [`frame`].

mod display_bar;
mod frame;
mod frame_job;
mod frame_scene;
#[cfg(not(target_arch = "wasm32"))]
mod gpu_view;
mod menus;
mod navigation;
mod output;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use output::{RenderExport, displayed_mesh, poll_render};
mod overlay;
mod overlay_line;
mod overlay_mark;
mod overlays;
pub(crate) mod properties;
mod relief_job;
mod scene_browser;
mod sight;
mod subject;
mod tool;
mod tool_strip;
mod view3d_state;
#[cfg(not(target_arch = "wasm32"))]
mod viewport_job;

use std::hash::{DefaultHasher, Hash, Hasher};

use craft_behavior::GesturePhase;
use craft_ui::canvas::{Canvas, NavigationOptions, PasteboardColor, ToolHost, tool_pass};
use craft_ui::contract::{LeastWidth, Pad, PadEdges, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::display::{Picture, PictureSize};
use craft_ui::layout_components::{Row, Stack};
use craft_ui::list::ThumbAspect;
use craft_ui::runtime::env::Env;
use craft_ui::sections::DropAction;
use craft_ui::style::{StyleCx, TypeRole};
use egui::{Align2, Rect, Ui, UiBuilder, pos2, vec2};
use materialcraft_engine::view_cmds::SCENES;
use serde_json::json;

pub use subject::Subject;
pub use tool::Tool;
pub use view3d_state::View3dState;

use crate::MaterialCraftApp;
use crate::commands::VIEW3D_SCOPE;
use crate::data_colors::ViewportInk;
use crate::graph_drag_payload::GraphDragPayload;
use crate::i18n::tr;
use crate::view_lettering;

/// The name of the shown mesh: a loaded mesh's file name, else the built-in scene's label
pub fn scene_label(app: &MaterialCraftApp) -> String {
    let id = &app.session.view3d.scene;
    if id == "custom"
        && let Some((name, _)) = &app.session.custom_mesh
    {
        return name.clone();
    }

    SCENES.iter().find(|(scene, _)| scene == id).map_or(id.as_str(), |(_, label)| label).to_string()
}

/// What the Properties panel shows besides the 3D view: when it changes, the panel goes back to it
fn panel_context(app: &MaterialCraftApp) -> u64 {
    let mut hasher = DefaultHasher::new();
    let session = &app.session;
    (session.document_id, session.graph, &session.selection, app.graph.inspected_node, &app.inspected_folder).hash(&mut hasher);
    format!("{:?} {:?}", app.inspected_graph, session.annotation_selection).hash(&mut hasher);
    (app.function_editor.is_some(), app.pattern_editor.is_some()).hash(&mut hasher);
    app.function_editor.as_ref().map(|editor| (&editor.selection, editor.inspected_node)).hash(&mut hasher);
    app.pattern_editor.as_ref().map(|editor| (&editor.selection, editor.inspected_node)).hash(&mut hasher);
    hasher.finish()
}

/// The frame's rect inside the area.
pub(crate) fn picture_rect(app: &MaterialCraftApp, area: Rect) -> Rect {
    frame::shown_rect(app, area)
}

pub(crate) use navigation::fired;

/// Show a part of the 3D view in the Properties panel, until something else is selected
pub(crate) fn inspect(app: &mut MaterialCraftApp, subject: Subject) {
    app.view3d.inspected = Some((subject, panel_context(app)));
    app.ui.dock.focus(crate::docking::Panel::Properties);
}

/// Stop showing a part of the 3D view in the Properties panel
pub(crate) fn uninspect(app: &mut MaterialCraftApp) {
    app.view3d.inspected = None;
}

/// The part of the 3D view the Properties panel shows, if it still shows one
pub(crate) fn inspected(app: &MaterialCraftApp) -> Option<Subject> {
    let (subject, context) = app.view3d.inspected?;
    (context == panel_context(app)).then_some(subject)
}

pub(crate) fn clear_stale_inspection(app: &mut MaterialCraftApp) {
    if app.view3d.inspected.is_some_and(|(_, context)| context != panel_context(app)) {
        app.view3d.inspected = None;
    }
}

pub(super) fn frame_view(app: &mut MaterialCraftApp) {
    let view = &app.session.view3d;
    let [width, height] = if view.override_resolution && !view.viewport_resolution {
        view.render_resolution
    } else {
        app.view3d.size.map_or([1, 1], |(width, height)| [width, height])
    };
    let aspect = width as f32 / height.max(1) as f32;
    app.run("view.3d.frame", json!({"aspect": aspect}));
}

/// Make the current view the one a reset and a new document start from, now and after a restart
fn save_default(app: &mut MaterialCraftApp) {
    if app.run("view.3d.saveDefault", json!({})).is_some() {
        app.ui.prefs.default_view3d = app.session.default_view3d.clone();
        app.toast(tr("Saved as the default 3D view"), false);
    }
}

/// The view: its menus and tool strip, the scene browser beside the picture, and the display bar under them.
pub fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let _ = Stack::new().sizing(Sizing::Fill).show(ui, |ui, _| {
        menus::show(app, ui);
        tool_strip::show(app, ui);

        let _ = Row::new().sizing(Sizing::Fill).show(ui, |ui, _| {
            if app.view3d.scene_browser {
                let browser = Stack::new().sizing(Sizing::FillHeight).width(LeastWidth::SideMenu);
                let _ = browser.pad(Pad::Control).pad_edges(PadEdges::Inline).show(ui, |ui, _| {
                    scene_browser::show(app, ui);
                });
            }
            picture(app, ui);
        });
        display_bar::show(app, ui);
    });
}

/// The picture: the rendered frame on a canvas whose tool gives the gestures, the helpers over it, the notices, and
/// the drop of a graph that applies its outputs.
fn picture(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let mut navigation = NavigationOptions::default();
    navigation.invert_wheel_zoom = app.ui.prefs.invert_zoom;
    let mut dropped = None;

    let _ = Stack::new().sizing(Sizing::Fill).command_scope(VIEW3D_SCOPE).show(ui, |ui, _| {
        let slot = DropAction::new(|_: &GraphDragPayload| true).sizing(Sizing::Fill).show(ui, |ui, _| {
            let accepting = DropAction::<GraphDragPayload>::accepting(ui);
            let _ = Canvas::new(tr("3D view")).pasteboard(PasteboardColor::DarkGray).navigation(navigation).show(ui, |ui, body| {
                // The body runs once more to measure: only the pass with a canvas has a tool host to run.
                let Some(pass) = tool_pass(&body.env) else { return };
                let ctx = ui.ctx().clone();
                let rect = body.rect;
                app.view3d.viewport = Some(rect);

                let mut tool = navigation::tool_for(app, &ctx, rect);
                let reply = ToolHost::new().run(ui, &pass, &mut tool);
                let wheeled = tool.wheeled;
                let moving = wheeled || reply.gesture.is_some_and(|phase| matches!(phase, GesturePhase::Begin | GesturePhase::Update));
                frame::render(app, &ctx, rect, moving);

                let env = Env::of(ui);
                let style_cx = StyleCx::of_env(&ctx, &env);
                let ink = style_cx.token_group::<ViewportInk>();
                let typography = &style_cx.tokens.tokens().typography;
                let (caption, body_style) = (typography.get(TypeRole::Caption), typography.get(TypeRole::Body));

                let area = frame::shown_rect(app, rect);
                let prepared = overlays::prepare(app, area, rect, ctx.pixels_per_point());
                let texture = app.view3d.texture();
                let alpha = app.session.view3d.alpha_view;
                let unassigned = app.session.material_outputs().is_empty();
                let aspect = ThumbAspect::new(area.width().round().clamp(1.0, 65535.0) as u16, area.height().round().clamp(1.0, 65535.0) as u16);

                ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                    let _ = Picture::painter(tr("Rendered frame"), aspect, |painter, shown| {
                        if let Some(texture) = texture {
                            painter.painter.image(texture, shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                        }
                        if let Some(prepared) = &prepared {
                            overlays::paint(painter, &ink, caption, prepared, rect, area);
                        }
                        let mut top = caption.line_height / 2.0;
                        let mut notice = |text: &str, style: craft_theme::TypeStyle| {
                            view_lettering::write(painter, &ink, rect.center_top() + vec2(0.0, top), Align2::CENTER_TOP, text, style, false);
                            top += style.line_height;
                        };
                        if alpha {
                            notice(tr("Alpha channel"), caption);
                        }
                        if unassigned {
                            notice(tr("Assign an image with View in 3D view, or connect Output nodes with material usages"), caption);
                        }
                        if accepting {
                            notice(tr("Drop to apply graph outputs"), body_style);
                        }
                    })
                    .extent(PictureSize::Fill)
                    .show(ui);
                });
            });
        });
        dropped = slot.output.dropped;
    });

    if let Some(graph) = dropped
        && (graph.document == app.session.document_id || app.run("package.activate", json!({"document": graph.document})).is_some())
    {
        app.run("view.3d.outputs", json!({"graph": graph.name}));
    }
}

#[cfg(test)]
mod inspection_tests {
    use super::*;
    use materialcraft_engine::core::NodeId;

    #[test]
    fn another_selection_discards_the_previous_3d_inspection() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), crate::UiState::default());
        inspect(&mut app, Subject::Camera);

        let previous = app.session.selection.clone();
        app.session.selection = vec![NodeId(u64::MAX)];
        app.reconcile_editors();
        app.session.selection = previous;

        assert_eq!(inspected(&app), None);
    }

    #[test]
    fn pattern_selection_discards_the_previous_3d_inspection() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), crate::UiState::default());
        app.pattern_editor = Some(crate::pattern::PatternEditor::new(app.session.graph, NodeId(0)));
        inspect(&mut app, Subject::Camera);
        assert_eq!(inspected(&app), Some(Subject::Camera));

        if let Some(editor) = &mut app.pattern_editor {
            editor.selection.push(1);
            editor.inspected_node = Some(1);
        }

        assert_eq!(inspected(&app), None);
    }
}
