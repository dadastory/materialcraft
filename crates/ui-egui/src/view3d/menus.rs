//! The 3D view's menu bar: Scene, Materials, Lights, Camera, Environment, Display and Renderer

use std::cell::RefCell;

use craft_ui::contract::{Props as _, Show as _};
use craft_ui::display::Divider;
use craft_ui::menu::{Menu, MenuBar, MenuItem, MenuTitle};
use egui::Ui;
use materialcraft_engine::Viewpoint;
use materialcraft_engine::geom::view::{HeightTechnique, MeshInfo, Shader};
use materialcraft_engine::view_cmds::{PLAIN_SCENES, SCENES};
use serde_json::json;

use super::Subject;
use crate::MaterialCraftApp;
use crate::i18n::tr;

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    // The bar holds every title's body at once; the bar runs one body per pass and a body never runs inside another,
    // so the borrows never overlap.
    let app = RefCell::new(app);
    let titles = vec![
        MenuTitle::new(tr("Scene"), |ui| scene(&mut app.borrow_mut(), ui)),
        MenuTitle::new(tr("Materials"), |ui| materials(&mut app.borrow_mut(), ui)),
        MenuTitle::new(tr("Lights"), |ui| {
            let app = &mut app.borrow_mut();
            edit_properties(app, ui, Subject::Lights);
            command(app, ui, "Reset Lights", "view.3d.resetLights");
        }),
        MenuTitle::new(tr("Camera"), |ui| camera(&mut app.borrow_mut(), ui)),
        MenuTitle::new(tr("Environment"), |ui| {
            let app = &mut app.borrow_mut();
            edit_properties(app, ui, Subject::Environment);
            command(app, ui, "Reset Environment", "view.3d.resetEnvironment");
        }),
        MenuTitle::new(tr("Display"), |ui| display(&mut app.borrow_mut(), ui)),
        MenuTitle::new(tr("Renderer"), |ui| {
            if MenuItem::new(tr("Edit settings")).show(ui).ran {
                super::inspect(&mut app.borrow_mut(), Subject::Renderer);
            }
            Divider::horizontal().show(ui);
            MenuItem::new(tr("CPU ray tracer")).radio_mark(true).enabled(false).show(ui);
        }),
    ];
    MenuBar::new(tr("3D view menu"), titles).in_view(true).keyboard(false).show(ui);
}

/// A menu item that runs a command without parameters
fn command(app: &mut MaterialCraftApp, ui: &mut Ui, label: &'static str, id: &str) {
    if MenuItem::new(tr(label)).show(ui).ran {
        app.run(id, json!({}));
    }
}

/// The item that shows a part of the view in the Properties panel
fn edit_properties(app: &mut MaterialCraftApp, ui: &mut Ui, subject: Subject) {
    if MenuItem::new(tr("Edit properties")).show(ui).ran {
        super::inspect(app, subject);
    }
}

/// A check row that switches one boolean `view.3d` setting and leaves the menu open
fn toggle(app: &mut MaterialCraftApp, ui: &mut Ui, label: &'static str, parameter: &str, on: bool) {
    if MenuItem::new(tr(label)).check(on).keep_open(true).show(ui).ran {
        app.run("view.3d", json!({parameter: !on}));
    }
}

fn scene(app: &mut MaterialCraftApp, ui: &mut Ui) {
    for (index, (id, label)) in SCENES.iter().enumerate() {
        if index == PLAIN_SCENES {
            Divider::horizontal().show(ui);
        }
        if MenuItem::new(tr(label)).radio_mark(app.session.view3d.scene == *id).show(ui).ran {
            app.run("view.3d", json!({"scene": id}));
        }
    }
    let custom = app.session.custom_mesh.as_ref().map(|(name, _)| name.clone());
    if let Some(name) = custom
        && MenuItem::new(name).radio_mark(app.session.view3d.scene == "custom").show(ui).ran
    {
        app.run("view.3d", json!({"scene": "custom"}));
    }
    if MenuItem::new(tr("Load mesh...")).show(ui).ran {
        crate::web_files::load_mesh(app);
    }

    Divider::horizontal().show(ui);
    let uv = app.session.view2d.uv;
    if MenuItem::new(tr("Display UVs in 2D View")).check(uv).show(ui).ran {
        app.run("view.2d", json!({"uv": !uv}));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        Divider::horizontal().show(ui);
        for (label, with_mesh) in [("Load State File...", false), ("Load State File With Mesh...", true)] {
            if MenuItem::new(tr(label)).show(ui).ran {
                super::output::load_state(app, with_mesh);
            }
        }
        Divider::horizontal().show(ui);
        if MenuItem::new(tr("Save Current State...")).show(ui).ran {
            super::output::save_state(app);
        }
    }
    if MenuItem::new(tr("Save Current State As Default")).show(ui).ran {
        super::save_default(app);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        Divider::horizontal().show(ui);
        if MenuItem::new(tr("Export Tessellated Geometry...")).show(ui).ran {
            super::output::export_geometry(app);
        }
    }

    Divider::horizontal().show(ui);
    command(app, ui, "Reset Scene", "view.3d.reset");
}

fn materials(app: &mut MaterialCraftApp, ui: &mut Ui) {
    Menu::submenu_row(ui, tr("Default"), |ui, _| {
        edit_properties(app, ui, Subject::Material);
        Divider::horizontal().show(ui);
        for &shader in Shader::ALL {
            shader_item(app, ui, shader);
        }

        Divider::horizontal().show(ui);
        if MenuItem::new(tr("Reset Common Parameters")).show(ui).ran {
            app.run("view.3d.resetMaterial", json!({"common": true}));
        }
        if MenuItem::new(tr("Reset Material")).show(ui).ran {
            app.run("view.3d.resetMaterial", json!({}));
            app.run("view.3d.clear", json!({}));
        }
        command(app, ui, "Clear material assignments", "view.3d.clear");
    });
}

/// A shader in the Materials menu: one with height opens its techniques, the mesh information
/// shader opens what it can show
fn shader_item(app: &mut MaterialCraftApp, ui: &mut Ui, shader: Shader) {
    let view = &app.session.view3d;
    let (current, technique, mesh_info) = (view.shader == shader, view.technique, view.mesh_info);
    let label = if shader == Shader::default() { format!("{} [{}]", tr(shader.label()), tr("Default")) } else { tr(shader.label()).to_string() };

    if shader == Shader::MeshInfo {
        Menu::submenu_row(ui, label, |ui, _| {
            for &shown in MeshInfo::ALL {
                if MenuItem::new(tr(shown.label())).radio_mark(current && mesh_info == shown).show(ui).ran {
                    app.run("view.3d", json!({"shader": shader.id(), "meshInfo": shown.id()}));
                }
            }
        });
    } else if shader.shows_height() {
        Menu::submenu_row(ui, label, |ui, _| {
            for &choice in HeightTechnique::ALL {
                if MenuItem::new(tr(choice.label())).radio_mark(current && technique == choice).show(ui).ran {
                    app.run("view.3d", json!({"shader": shader.id(), "technique": choice.id()}));
                }
            }
        });
    } else if MenuItem::new(label).radio_mark(current).show(ui).ran {
        app.run("view.3d", json!({"shader": shader.id()}));
    }
}

fn camera(app: &mut MaterialCraftApp, ui: &mut Ui) {
    edit_properties(app, ui, Subject::Camera);
    Divider::horizontal().show(ui);
    // The chord rows are catalog commands: their labels and chords come from the command board and a pick fires
    // through the runtime to `view3d::fired`.
    MenuItem::command("view3d.frame").show(ui);
    Menu::submenu_row(ui, tr("Viewpoint"), |ui, _| {
        for viewpoint in Viewpoint::ALL {
            if MenuItem::new(tr(viewpoint.label)).show(ui).ran {
                app.run("view.3d.viewpoint", json!({"name": viewpoint.id}));
            }
        }
    });

    Divider::horizontal().show(ui);
    MenuItem::command("view3d.saveRender").show(ui);
    MenuItem::command("view3d.copyRender").show(ui);

    Divider::horizontal().show(ui);
    MenuItem::command("view3d.resetCamera").show(ui);
    MenuItem::command("view3d.resetSelected").show(ui);
}

fn display(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let view = app.session.view3d.clone();
    toggle(app, ui, "Wireframe", "wireframe", view.wireframe);

    Divider::horizontal().show(ui);
    toggle(app, ui, "Axis", "axis", view.show_axis);
    toggle(app, ui, "Backface culling", "backfaceCulling", view.backface_culling);
    toggle(app, ui, "Bounding box", "boundingBox", view.bounding_box);
    toggle(app, ui, "Grid", "grid", view.show_grid);
    toggle(app, ui, "Light", "lightHelpers", view.light_helpers);
    toggle(app, ui, "Vertex tangent space", "vertexTangentSpace", view.vertex_tangent_space);

    Divider::horizontal().show(ui);
    toggle(app, ui, "Resolution", "resolution", view.show_resolution);
    toggle(app, ui, "Scene stats", "sceneStats", view.scene_stats);
    toggle(app, ui, "FPS", "fps", view.fps);
}
