//! The literal editor of one node parameter, a framework control per value type. Every edit goes through
//! `edit_commit::send`, so one gesture is one undo step.

use super::caption::{caption, line, marked};
use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::IconId;
use craft_behavior::value::{EditEvent, EditEvents, GestureId};
use craft_color_ui::ui::gradient::{ColorStop, GradientEditor, GradientStops, StopRows, StopRules};
use craft_color_ui::ui::{ColorPopover, PickedColor};
use craft_imaging::ui::histogram::ChannelColor;
use craft_imaging::ui::{Curve as CurveShape, CurveChannel, CurveEditor, PointHandles};
use craft_theme::Srgba;
use craft_ui::buttons::Button;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, Sizing};
use craft_ui::display::Text;
use craft_ui::form::{FieldDecimals, SliderField, SliderFieldLayout};
use craft_ui::pickers::Select;
use craft_ui::text::TextField;
use egui::Ui;
use materialcraft_engine::core::{Curve, CurvePoint, Gradient, GradientKey, NodeId, Value};
use materialcraft_engine::image::{linear_to_srgb, srgb_to_linear};
use materialcraft_engine::nodes::ParameterDefinition;
use serde_json::{Value as JsonValue, json};

/// The top level of a curve's input and output in the editor: the engine's `0..1` scaled to whole levels.
const CURVE_LEVELS: u32 = 1000;
/// The most points a curve holds; the engine has no cap, so this is far above any curve a person draws.
const CURVE_MAX_POINTS: usize = 4096;
/// The widest span of a float range that still shows a decimal place per tenth; a wider one shows one decimal, a
/// narrower one three.
const COARSE_SPAN: f64 = 20.0;

/// Where a parameter row's edits go: the events, each carrying the parameter's value as `graph.node.param` takes it.
pub(crate) type Sender<'s> = &'s mut dyn FnMut(&mut MaterialCraftApp, &EditEvents<JsonValue>);

/// Hands `events` to `out`, `value` turning an event's value into the JSON a parameter takes.
fn send<T: Clone>(app: &mut MaterialCraftApp, out: Sender<'_>, events: &EditEvents<T>, value: impl Fn(&T) -> JsonValue) {
    if !events.is_empty() {
        out(app, &events.clone().map(|shown| value(&shown)));
    }
}

/// The editor's `shown` points (in `level` units) as an engine curve. The editor moves positions only, so each point
/// keeps the handles, broken-handle flags and lock of the `saved` point it came from: the saved point at the same
/// position, or, when the edit kept the count (a drag), a saved point no shown point sits on, in order, so a point
/// dragged past its neighbours keeps its own. An added point gets none.
fn with_saved_handles(saved: &Curve, shown: &[[f32; 2]], level: f32) -> Curve {
    let same_count = saved.points.len() == shown.len();
    let all: &[CurvePoint] = &saved.points;
    let mut free = vec![true; all.len()];
    let mut take = move |matches: &dyn Fn(&CurvePoint) -> bool| {
        let index = all.iter().zip(&free).position(|(point, free)| *free && matches(point))?;
        if let Some(slot) = free.get_mut(index) {
            *slot = false;
        }
        all.get(index)
    };
    // The points the edit left in place first, so the moved ones take only what is left
    let placed: Vec<Option<&CurvePoint>> = shown.iter().map(|&[x, y]| take(&|point: &CurvePoint| point.x * level == x && point.y * level == y)).collect();
    let sources: Vec<Option<&CurvePoint>> =
        placed.into_iter().map(|source| source.or_else(|| if same_count { take(&|_: &CurvePoint| true) } else { None })).collect();
    let points = shown
        .iter()
        .zip(sources)
        .map(|(&[x, y], source)| {
            let (x, y) = (x / level, y / level);
            source.map_or_else(|| CurvePoint::new(x, y), |point| CurvePoint { x, y, ..*point })
        })
        .collect();
    Curve { points }
}

/// The output of every input level `0..=levels` of the editor's `shown` points, as the engine evaluates the curve
/// with `saved`'s handles: the editor draws the curve the node cooks, not a plain smooth curve through the points.
fn preview_samples(saved: &Curve, shown: &[[f32; 2]], levels: u32) -> Vec<f32> {
    let level = levels.max(1) as f32;
    let curve = with_saved_handles(saved, shown, level);
    (0..=levels).map(|input| curve.eval(input as f32 / level) * level).collect()
}

/// The curve whose point metadata an edit of `current` keeps: the one the running gesture began on, kept under `key`.
/// Updates reach the engine as they come, so a point dragged off the plot is gone from `current` mid-gesture; reading
/// the start gives it back its handles, broken-handle flags and lock when the same drag brings it back.
fn gesture_start(ctx: &egui::Context, key: egui::Id, current: &Curve, events: &EditEvents<CurveShape>) -> Curve {
    let gesture = events.iter().find_map(EditEvent::id);
    let stored = ctx.data(|data| data.get_temp::<(GestureId, Curve)>(key));
    let start = match stored {
        Some((id, start)) if !events.began() && Some(id) == gesture => start,
        _ => current.clone(),
    };
    ctx.data_mut(|data| match gesture {
        _ if events.ended().is_some() => {
            data.remove::<(GestureId, Curve)>(key);
        }
        Some(id) if events.began() => {
            data.insert_temp(key, (id, start.clone()));
        }
        _ => {}
    });
    start
}

/// A colour of the engine (linear RGBA) as the picker shows it (encoded sRGB).
pub(super) fn to_picked(color: [f32; 4]) -> PickedColor {
    PickedColor::rgb(Srgba::new(linear_to_srgb(color[0]), linear_to_srgb(color[1]), linear_to_srgb(color[2]), color[3]))
}

/// The linear RGB of a colour the picker made; the alpha is the caller's, since the picker here edits colour only.
pub(super) fn from_picked(picked: &PickedColor) -> [f32; 3] {
    [srgb_to_linear(picked.color.r), srgb_to_linear(picked.color.g), srgb_to_linear(picked.color.b)]
}

/// A slider field over `range` showing `decimals` places: the track, then the number on the same line, under the
/// row's caption.
pub(super) fn slider<'a>(label: &str, value: f64, range: std::ops::RangeInclusive<f64>, decimals: usize) -> SliderField<'a> {
    SliderField::new(label.to_owned(), Bind::given(value), range)
        .step(10f64.powi(-(decimals as i32)))
        .typed_decimals(decimals)
        // Zeros included, as 0.4.1's sliders showed them ("0.750", not "0.75")
        .field_decimals(FieldDecimals::Step)
        .layout(SliderFieldLayout::Inline)
}

/// Where a row's actions go: drawn at the end of its caption line.
pub(crate) type Actions<'s> = &'s mut dyn FnMut(&mut Ui);

/// A Properties row of one number: `caption` over a slider of `range` showing `decimals` places. The rows that are not
/// node parameters (sizes, seeds) share it, so every slider in the panel has one layout.
pub(super) fn slider_row(ui: &mut Ui, caption: &str, value: f64, range: std::ops::RangeInclusive<f64>, decimals: usize) -> EditEvents<f64> {
    super::caption::caption(ui, caption, false);
    slider(caption, value, range, decimals).show(ui).edit.events
}

/// The literal editor of a parameter as the parameter's row shows it: its caption above its control, italic with a
/// trailing " *" while `unsaved`, and `actions` at the caption line's end.
pub(super) fn param_row(
    app: &mut MaterialCraftApp,
    ui: &mut Ui,
    node: NodeId,
    parameter: &ParameterDefinition,
    current: Value,
    unsaved: bool,
    actions: Actions<'_>,
) {
    let mut out = |app: &mut MaterialCraftApp, events: &EditEvents<JsonValue>| {
        let _ = crate::edit_commit::send(app, events, "graph.node.param", |shown| json!({"id": node.0, "param": parameter.id, "value": shown}));
    };
    param_row_with(app, ui, node, parameter, current, unsaved, &mut out, actions);
}

/// `param_row` with the edits handed to `out`: the FX-Map's node parameters share the material node's rows.
pub(crate) fn param_row_with(
    app: &mut MaterialCraftApp,
    ui: &mut Ui,
    node: NodeId,
    parameter: &ParameterDefinition,
    current: Value,
    unsaved: bool,
    out: Sender<'_>,
    actions: Actions<'_>,
) {
    let label = tr(parameter.label);

    // The checkbox uses its visible caption as its accessible name, without an unsaved mark
    match &current {
        Value::Bool(value) => {
            let events = line(ui, |ui| Checkbox::new(Bind::given(*value)).label(label).show(ui).events, &mut *actions).unwrap_or_default();
            send(app, out, &events, |shown| json!(shown));
            return;
        }
        Value::PatternGraph(graph) => {
            let count = graph.nodes.len();
            line(
                ui,
                |ui| {
                    let text = Text::new(format!("{}: {count} nodes", marked(label, unsaved)));
                    let _ = if unsaved { text.italic() } else { text }.show(ui);
                },
                &mut *actions,
            );
            return;
        }
        _ => {
            line(ui, |ui| caption(ui, label, unsaved), &mut *actions);
        }
    }

    match current {
        Value::Float(value) => {
            const DEGREES_PER_TURN: f64 = 360.0;

            // Display angles in degrees and store them in turns
            let (display_scale, range) = if parameter.angle {
                (DEGREES_PER_TURN, -DEGREES_PER_TURN..=DEGREES_PER_TURN)
            } else {
                (1.0, f64::from(parameter.min.min(value))..=f64::from(parameter.max.max(value)))
            };
            let decimals = if range.end() - range.start() > COARSE_SPAN { 1 } else { 3 };

            let events = slider(label, f64::from(value) * display_scale, range, decimals).show(ui).edit.events;
            send(app, out, &events, |shown| json!((shown / display_scale) as f32));
        }
        Value::Int(integer) => {
            let range = f64::from(parameter.min).min(f64::from(integer))..=f64::from(parameter.max).max(f64::from(integer));
            let events = slider(label, f64::from(integer), range, 0).show(ui).edit.events;

            // Send Begin to close the previous undo step even when the value has not changed
            send(app, out, &events, |shown| json!(shown.round() as i32));
        }
        Value::Float2(value) => {
            for (index, axis) in ["X", "Y"].into_iter().enumerate() {
                let range = f64::from(parameter.min.min(value[index]))..=f64::from(parameter.max.max(value[index]));
                let events = slider(axis, f64::from(value[index]), range, 3).show(ui).edit.events;
                send(app, out, &events, |shown| {
                    let mut components = value;
                    components[index] = *shown as f32;
                    json!(components)
                });
            }
        }
        Value::Int2(value) => {
            for (index, axis) in ["X", "Y"].into_iter().enumerate() {
                let range = f64::from(parameter.min)..=f64::from(parameter.max);
                let events = slider(axis, f64::from(value[index]), range.clone(), 0).show(ui).edit.events;
                send(app, out, &events, |shown| {
                    let mut components = value;
                    components[index] = shown.round() as i32;
                    json!(components)
                });
            }
        }
        Value::Bool(_) | Value::PatternGraph(_) => {}
        Value::Float3(_) | Value::Float4(_) | Value::Int3(_) | Value::Int4(_) => {
            let events = crate::value_editor::show(ui, &current);
            send(app, out, &events, |shown| serde_json::to_value(shown).unwrap_or_default());
        }
        Value::Color(color) => {
            let events = ColorPopover::new(label, Bind::given(to_picked(color))).wide().show(ui).events;

            // Keep the parameter's alpha when the picker edits its colour
            send(app, out, &events, |picked| {
                let [r, g, b] = from_picked(picked);
                json!([r, g, b, color[3]])
            });
        }
        Value::Enum(selected) => {
            let entries: Vec<Entry<u32>> = parameter.options.iter().enumerate().map(|(index, option)| Entry::new(index as u32, tr(option))).collect();
            let events = Select::new(label, Bind::given(selected), &entries).placeholder("?").sizing(Sizing::FillWidth).show(ui).events;
            send(app, out, &events, |shown| json!(shown));
        }
        Value::Text(text) if parameter.resource => {
            let entries: Vec<Entry<String>> =
                app.session.pkg.resources.iter().map(|resource| Entry::new(resource.name.clone(), resource.name.clone())).collect();
            let events = Select::new(label, Bind::given(text), &entries).placeholder(tr("(checker)")).sizing(Sizing::FillWidth).show(ui).events;
            send(app, out, &events, |shown| json!(shown));

            let is_svg_node = app.session.graph().ok().and_then(|graph| graph.node(node).ok()).is_some_and(|node| node.def == "svg");
            let (import_label, import_command) =
                if is_svg_node { (tr("Import SVG..."), "file.importVector") } else { (tr("Import bitmap..."), "file.importBitmap") };
            if Button::new(import_label).icon(IconId::new("image")).show(ui).clicked() {
                crate::menus::invoke(app, ui.ctx(), import_command);
            }
        }
        Value::Text(text) => {
            let events = TextField::new(label, Bind::given(text)).sizing(Sizing::FillWidth).show(ui).events;
            send(app, out, &events, |shown| json!(shown));
        }
        Value::Curve(curve) => {
            let level = CURVE_LEVELS as f32;
            let shape = CurveShape::smooth(curve.points.iter().map(|point| [point.x * level, point.y * level]).collect());
            let channels = [CurveChannel::new(label, ChannelColor::Accent)];

            let events = CurveEditor::new(label, Bind::given(shape))
                .channels(&channels)
                .handles(PointHandles::Round)
                .fields(false)
                .bars(false)
                .levels(CURVE_LEVELS)
                .max_points(CURVE_MAX_POINTS)
                .sampler(|points: &[[f32; 2]]| preview_samples(&curve, points, CURVE_LEVELS))
                .show(ui)
                .edit
                .events;

            let saved = gesture_start(ui.ctx(), egui::Id::unique(("curve gesture", node.0, parameter.id)), &curve, &events);
            send(app, out, &events, |shown| {
                serde_json::to_value(Value::Curve(with_saved_handles(&saved, shown.points().unwrap_or_default(), level))).unwrap_or_default()
            });
        }
        Value::Gradient(gradient) => {
            let stops = GradientStops::new(
                gradient
                    .keys
                    .iter()
                    .map(|key| {
                        let [r, g, b, a] = key.color;
                        ColorStop::new(key.pos, Srgba::new(linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(b), a)).with_midpoint(key.midpoint)
                    })
                    .collect(),
            );

            let events = GradientEditor::new(label, Bind::given(stops))
                .rules(StopRules::new(StopRows::Combined))
                .midpoints(false)
                .opacity_midpoints(false)
                .show(ui)
                .edit
                .events;
            send(app, out, &events, |shown| {
                let keys = shown
                    .color
                    .iter()
                    .map(|stop| GradientKey {
                        pos: stop.location,
                        color: [srgb_to_linear(stop.color.r), srgb_to_linear(stop.color.g), srgb_to_linear(stop.color.b), stop.color.a],
                        midpoint: stop.midpoint,
                    })
                    .collect();
                serde_json::to_value(Value::Gradient(Gradient { keys })).unwrap_or_default()
            });
        }
        Value::Function(function) => {
            super::function_card::show(app, ui, node, parameter.id, &function);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards against an edit sending bare positions: the file's handles and broken-handle flags would be lost on
    /// every point, changing the curve's shape on save.
    #[test]
    fn a_curve_edit_keeps_the_saved_handles_of_its_points() {
        let level = CURVE_LEVELS as f32;
        let handled = |x: f32, y: f32| CurvePoint { left: Some([x - 0.05, y]), right: Some([x + 0.05, y]), left_broken: true, ..CurvePoint::new(x, y) };
        let saved = Curve { points: vec![handled(0.0, 0.25), handled(0.5, 0.5), handled(1.0, 0.75)] };
        let shown = |points: &[[f32; 2]]| points.iter().map(|[x, y]| [x * level, y * level]).collect::<Vec<_>>();

        let dragged = with_saved_handles(&saved, &shown(&[[0.0, 0.25], [0.6, 0.4], [1.0, 0.75]]), level);
        assert!(dragged.points.iter().zip(&saved.points).all(|(edited, saved)| edited.left == saved.left && edited.left_broken));
        assert!(dragged.points[1].x > saved.points[1].x);

        let added = with_saved_handles(&saved, &shown(&[[0.0, 0.25], [0.25, 0.3], [0.5, 0.5], [1.0, 0.75]]), level);
        assert!(added.points[1].left.is_none());
        assert!([0, 2, 3].iter().all(|&index| added.points[index].right.is_some()));
    }

    /// Guards against reading the handles from the curve as the engine holds it mid-drag: a point dragged off the plot
    /// is removed there, so bringing it back in the same drag would give it none.
    #[test]
    fn a_point_dragged_off_and_back_keeps_its_handles() {
        let level = CURVE_LEVELS as f32;
        let handled = |x: f32, y: f32| CurvePoint { left: Some([x - 0.05, y]), right: Some([x + 0.05, y]), left_broken: true, ..CurvePoint::new(x, y) };
        let saved = Curve { points: vec![handled(0.0, 0.25), handled(0.5, 0.5), handled(1.0, 0.75)] };
        let shape = |points: &[[f32; 2]]| CurveShape::smooth(points.iter().map(|[x, y]| [x * level, y * level]).collect());
        let (ctx, key, gesture) = (egui::Context::default(), egui::Id::unique("curve"), GestureId::new(7));

        // The drag leaves the plot: the engine's curve loses the middle point
        let mut off = EditEvents::new();
        off.push(EditEvent::begin(gesture, craft_behavior::value::Mixed::Same(shape(&[[0.0, 0.25], [0.5, 0.5], [1.0, 0.75]])), "Curve".into(), None));
        off.push(EditEvent::update(gesture, shape(&[[0.0, 0.25], [1.0, 0.75]])));
        let start = gesture_start(&ctx, key, &saved, &off);
        let removed = with_saved_handles(&start, off.landed().and_then(CurveShape::points).unwrap_or_default(), level);
        assert_eq!(removed.points.len(), 2);

        // ...and comes back before release
        let mut back = EditEvents::new();
        back.push(EditEvent::commit(
            gesture,
            craft_behavior::value::Mixed::Same(shape(&[[0.0, 0.25], [0.5, 0.5], [1.0, 0.75]])),
            shape(&[[0.0, 0.25], [0.6, 0.4], [1.0, 0.75]]),
        ));
        let start = gesture_start(&ctx, key, &removed, &back);
        let returned = with_saved_handles(&start, back.landed().and_then(CurveShape::points).unwrap_or_default(), level);
        assert_eq!(returned.points[1].left, saved.points[1].left, "the returned point keeps its handles");
        assert!(returned.points[1].left_broken);

        // The gesture's end forgets its start
        assert!(ctx.data(|data| data.get_temp::<(GestureId, Curve)>(key)).is_none());
    }

    /// Guards against restoring metadata by index: a point dragged past its neighbour keeps its own handles, and the
    /// neighbour keeps its own.
    #[test]
    fn a_point_moved_past_its_neighbour_keeps_its_own_handles() {
        let level = CURVE_LEVELS as f32;
        let handled =
            |x: f32, y: f32, broken: bool| CurvePoint { left: Some([x - 0.05, y]), right: Some([x + 0.05, y]), left_broken: broken, ..CurvePoint::new(x, y) };
        let saved = Curve { points: vec![handled(0.2, 0.2, false), handled(0.5, 0.5, true), handled(0.8, 0.8, false)] };

        // The middle point comes back at x = 0.1, before the first one
        let shown = [[0.1 * level, 0.4 * level], [0.2 * level, 0.2 * level], [0.8 * level, 0.8 * level]];
        let returned = with_saved_handles(&saved, &shown, level);

        assert_eq!(returned.points[0].left, saved.points[1].left, "the moved point keeps its own handles");
        assert!(returned.points[0].left_broken);
        assert_eq!(returned.points[1].left, saved.points[0].left, "the point it moved past keeps its own");
        assert!(!returned.points[1].left_broken);
        assert_eq!(returned.points[2].left, saved.points[2].left);
    }

    /// Guards against previewing every curve as the same smooth shape: two curves on the same points with different
    /// handles draw differently, each as the engine evaluates it.
    #[test]
    fn the_curve_preview_follows_the_stored_handles() {
        let level = CURVE_LEVELS as f32;
        let plain = Curve { points: vec![CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.0)] };
        let bent = Curve { points: vec![CurvePoint { right: Some([0.0, 1.0]), ..CurvePoint::new(0.0, 0.0) }, CurvePoint::new(1.0, 1.0)] };
        let shown = [[0.0, 0.0], [level, level]];

        let (plain_samples, bent_samples) = (preview_samples(&plain, &shown, CURVE_LEVELS), preview_samples(&bent, &shown, CURVE_LEVELS));

        assert_eq!(plain_samples.len(), CURVE_LEVELS as usize + 1);
        let middle = CURVE_LEVELS as usize / 2;
        assert!((plain_samples[middle] - plain.eval(0.5) * level).abs() < 1e-3, "the straight curve stays straight");
        assert!((bent_samples[middle] - bent.eval(0.5) * level).abs() < 1e-3, "the preview is the engine's curve");
        assert!(bent_samples[middle] > plain_samples[middle] + 1.0, "the handle bends the preview");
    }
}
