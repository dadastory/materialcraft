//! The 3D view's saved default, Properties hand-off, keys and pointer input change the view.
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use materialcraft_engine::View3d;
use materialcraft_ui_egui::view3d::Tool;
use materialcraft_ui_egui::{MaterialCraftApp, UiState, properties, view3d};
use serde_json::json;

/// The 3D view above the Properties panel, as one small window
fn harness() -> Harness<'static, MaterialCraftApp> {
    let app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
    let mut harness = Harness::builder()
        .with_context_setup(|ctx| {
            MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
        })
        .with_size(vec2(900.0, 900.0))
        .build_ui_state(
            |ui, app: &mut MaterialCraftApp| {
                let whole = ui.available_rect_before_wrap();
                let (view, panel) = whole.split_top_bottom_at_y(whole.top() + 420.0);
                view3d::show(app, &mut ui.new_child(egui::UiBuilder::new().max_rect(view)));
                properties::show(app, &mut ui.new_child(egui::UiBuilder::new().max_rect(panel)));
            },
            app,
        );
    harness.run_steps(6);
    harness
}

/// The whole window, whose default dock shows the 3D view, the 2D view and Properties together
fn app_harness(size: Vec2) -> Harness<'static, MaterialCraftApp> {
    let app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
    let mut harness = Harness::builder().with_size(size).build_eframe(|cc| {
        MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        app
    });
    harness.run_steps(6);
    harness
}

/// A window tall and narrow enough that the dock gives the 3D picture a portrait rect
const PORTRAIT_WINDOW: Vec2 = vec2(480.0, 1200.0);

#[test]
fn frame_key_fits_a_portrait_viewport() {
    let mut harness = app_harness(PORTRAIT_WINDOW);
    let area = picture(&harness);
    assert!(area.width() < area.height());

    // A press on the picture gives it the keys
    harness.get_by_role_and_label(Role::Canvas, "3D view").click();
    harness.run_steps(2);
    harness.key_press(Key::F);
    harness.run_steps(2);

    assert!(view(&harness).distance > view(&harness).framing_distance());
}

fn view<'harness>(harness: &'harness Harness<'static, MaterialCraftApp>) -> &'harness View3d {
    &harness.state().session.view3d
}

fn click(harness: &mut Harness<'static, MaterialCraftApp>, role: Role, label: &str) {
    harness.get_by_role_and_label(role, label).click();
    harness.run_steps(4);
}

/// Pick a part of the view in the subject `Segmented` of the Properties panel
fn show_part(harness: &mut Harness<'static, MaterialCraftApp>, label: &str) {
    click(harness, Role::RadioButton, label);
}

/// Open a menu of the view's menu bar and click through to an item: the bar's titles are menu items too
fn choose(harness: &mut Harness<'static, MaterialCraftApp>, path: &[&str]) {
    for label in path {
        click(harness, Role::MenuItem, label);
    }
}

fn picture(harness: &Harness<'static, MaterialCraftApp>) -> Rect {
    harness.get_by_role_and_label(Role::Canvas, "3D view").rect()
}

fn press(harness: &mut Harness<'static, MaterialCraftApp>, button: PointerButton, position: Pos2, pressed: bool) {
    harness.event(Event::PointerButton { pos: position, button, pressed, modifiers: Modifiers::NONE });
    harness.run_steps(2);
}

/// Press `button` at `from`, move to `to` in steps and release there, with `modifiers` held
fn drag(harness: &mut Harness<'static, MaterialCraftApp>, button: PointerButton, modifiers: Modifiers, from: Pos2, to: Pos2) {
    harness.event(Event::ModifiersChanged(modifiers));
    harness.hover_at(from);
    harness.run_steps(2);
    press(harness, button, from, true);
    for step in 1..=4 {
        harness.hover_at(from + (to - from) * (step as f32 / 4.0));
        harness.run_steps(2);
    }
    press(harness, button, to, false);
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run_steps(2);
}

#[test]
fn the_menus_run_their_commands() {
    let mut harness = harness();

    // The default is what a reset goes back to, and what the preferences keep for the next start
    harness.state_mut().run("view.3d", json!({"scene": "torus", "grid": true})).unwrap();
    choose(&mut harness, &["Scene", "Save Current State As Default"]);
    harness.state_mut().run("view.3d", json!({"scene": "cube", "grid": false})).unwrap();
    choose(&mut harness, &["Scene", "Reset Scene"]);
    assert_eq!((view(&harness).scene.as_str(), view(&harness).show_grid), ("torus", true));
    assert_eq!(harness.state().ui.prefs.default_view3d.as_ref().map(|saved| saved.scene.as_str()), Some("torus"));
}

#[test]
fn the_properties_panel_edits_the_part_the_view_asks_for() {
    let mut harness = harness();
    assert_eq!(harness.query_all_by_label("Focal Length (mm)").count(), 0, "the panel starts on the graph");

    choose(&mut harness, &["Camera", "Edit properties"]);
    assert!(harness.query_all_by_label("Focal Length (mm)").count() > 0);

    // The subject picker switches between the parts of the view
    show_part(&mut harness, "Lights");
    assert_eq!(harness.query_all_by_role_and_label(Role::CheckBox, "Enabled").count(), 3, "the ambient light and the two point lights");
    assert_eq!(harness.query_all_by_label("Focal Length (mm)").count(), 0);

    // Selecting a node gives the panel back to it
    let node = harness.state().session.graph().unwrap().nodes[0].id;
    harness.state_mut().session.selection = vec![node];
    harness.run_steps(4);
    assert_eq!(harness.query_all_by_role_and_label(Role::CheckBox, "Enabled").count(), 0);
}

/// Guards the 3D properties against a render storm (review item 4): a part shown with no input sends no `view.3d`
/// edit, so its colours and numbers do not drift through their sRGB and float round trips and re-render every pass.
#[test]
fn the_properties_panel_leaves_the_view_as_it_is_until_a_control_is_edited() {
    let mut harness = harness();
    let before = view(&harness).clone();
    choose(&mut harness, &["Camera", "Edit properties"]);
    for part in ["Material", "Lights", "Camera", "Environment", "Renderer"] {
        show_part(&mut harness, part);
        harness.run_steps(4);
        assert_eq!(*view(&harness), before, "showing {part} changed the view");
    }
}

#[test]
fn typed_uv_repeats_can_exceed_the_slider_track_limit() {
    let mut harness = harness();
    choose(&mut harness, &["Materials", "Default", "Edit properties"]);

    let input = harness.get_by_role_and_label(Role::SpinButton, "Tiling");
    input.click();
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.event(Event::Text("32".into()));
    harness.run_steps(4);

    assert_eq!(view(&harness).tiling, 32.0);
}

#[test]
fn dragging_moves_the_camera_or_the_active_light() {
    let mut harness = harness();
    let area = picture(&harness);
    let (from, to) = (area.center(), area.center() + vec2(60.0, 30.0));
    let start = view(&harness).clone();

    drag(&mut harness, PointerButton::Primary, Modifiers::NONE, from, to);
    let orbited = view(&harness).clone();
    assert!(orbited.yaw != start.yaw && orbited.pitch != start.pitch, "the primary button orbits");
    assert_eq!((orbited.target, orbited.distance), (start.target, start.distance));

    drag(&mut harness, PointerButton::Middle, Modifiers::NONE, from, to);
    let panned = view(&harness).clone();
    assert!(panned.target != orbited.target, "the middle button pans");
    assert_eq!((panned.yaw, panned.distance), (orbited.yaw, orbited.distance));

    drag(&mut harness, PointerButton::Secondary, Modifiers::ALT, from, to);
    let zoomed = view(&harness).clone();
    assert!(zoomed.distance > panned.distance, "dragging the secondary button down moves away");
    assert_eq!(zoomed.target, panned.target);

    // The Light tool moves the first point light and switches it on
    assert!(!view(&harness).lights[0].enabled);
    harness.state_mut().view3d.tool = Tool::Light;
    drag(&mut harness, PointerButton::Primary, Modifiers::NONE, from, to);
    let lit = view(&harness).lights[0];
    assert!(lit.enabled && lit.yaw != start.lights[0].yaw && lit.pitch != start.lights[0].pitch);
    assert_eq!(view(&harness).yaw, orbited.yaw, "the camera stays");

    drag(&mut harness, PointerButton::Secondary, Modifiers::NONE, from, to);
    assert!(view(&harness).lights[0].distance > lit.distance);
}

#[test]
fn a_second_button_does_not_steal_a_running_orbit() {
    let mut h = app_harness(vec2(1400.0, 900.0));
    let pos = picture(&h).center();
    h.hover_at(pos);
    press(&mut h, PointerButton::Primary, pos, true);
    let middle = pos + vec2(30.0, 0.0);
    h.hover_at(middle);
    h.run_steps(2);
    let before = view(&h).yaw;
    press(&mut h, PointerButton::Secondary, middle, true);
    press(&mut h, PointerButton::Secondary, middle, false);
    let end = middle + vec2(30.0, 0.0);
    h.hover_at(end);
    h.run_steps(2);
    press(&mut h, PointerButton::Primary, end, false);
    assert_ne!(view(&h).yaw, before);
}

#[test]
fn clicks_select_the_mesh_and_keys_act_on_the_focused_picture() {
    let mut harness = app_harness(vec2(1400.0, 900.0));
    let area = picture(&harness);
    harness.state_mut().view3d.tool = Tool::Select;

    harness.hover_at(area.center());
    harness.run_steps(2);
    press(&mut harness, PointerButton::Primary, area.center(), true);
    press(&mut harness, PointerButton::Primary, area.center(), false);
    assert!(harness.state().view3d.selected, "a click on the mesh selects it");

    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(!harness.state().view3d.selected, "Escape clears the selection");

    let corner = area.left_top() + vec2(6.0, 6.0);
    harness.state_mut().view3d.selected = true;
    harness.hover_at(corner);
    harness.run_steps(2);
    press(&mut harness, PointerButton::Primary, corner, true);
    press(&mut harness, PointerButton::Primary, corner, false);
    assert!(!harness.state().view3d.selected, "a click beside the mesh selects nothing");

    harness.state_mut().session.view3d.yaw = 120.0;
    harness.state_mut().session.view3d.target = [0.4, 0.0, 0.0];
    harness.key_press(Key::F);
    harness.run_steps(2);
    assert_eq!((view(&harness).yaw, view(&harness).target), (120.0, [0.0; 3]), "F frames the mesh from where the camera is");
    harness.key_press(Key::R);
    harness.run_steps(2);
    assert_eq!(view(&harness).yaw, 35.0, "R puts the camera back");

    // Shift+R also puts the camera's properties back
    harness.state_mut().run("view.3d", json!({"focalLength": 80.0, "yaw": 200.0})).unwrap();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::R);
    harness.run_steps(2);
    assert_eq!((view(&harness).focal_length, view(&harness).yaw), (35.0, 35.0));

    // One notch of the wheel moves the camera away by a fortieth of its distance
    let distance = view(&harness).distance;
    harness.hover_at(area.center());
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(30);
    let moved = view(&harness).distance / distance;
    assert!(moved > 1.0 && (moved - 0.025f32.exp()).abs() < 0.002, "scrolling down moves away by 2.5%: {moved}");

    // The same wheel motion now zooms towards the mesh, without changing a pan's direction.
    harness.state_mut().ui.prefs.invert_zoom = true;
    harness.run_steps(2);
    let before = view(&harness).distance;
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(30);
    assert!(view(&harness).distance < before, "Invert Wheel Zoom makes the same notch zoom in");
}

#[test]
fn temporary_light_controls_leave_control_shift_drag_for_the_environment() {
    let mut harness = harness();
    let from = picture(&harness).center();
    let to = from + vec2(60.0, 30.0);
    let start = view(&harness).clone();
    drag(&mut harness, PointerButton::Primary, Modifiers::SHIFT, from, to);
    let lit = view(&harness).lights[0];
    assert!(lit.enabled && lit.yaw != start.lights[0].yaw);
    assert_eq!(view(&harness).yaw, start.yaw);
    drag(&mut harness, PointerButton::Secondary, Modifiers::SHIFT, from, to);
    let moved = view(&harness).lights[0];
    assert!(moved.distance > lit.distance);
    drag(&mut harness, PointerButton::Secondary, Modifiers::SHIFT | Modifiers::CTRL, from, to);
    assert_ne!(view(&harness).env_rotation, start.env_rotation);
    assert_eq!(view(&harness).lights[0], moved);
}
