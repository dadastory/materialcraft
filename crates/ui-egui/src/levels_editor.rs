use craft_behavior::value::{EditEvent, EditEvents, Mixed};
use craft_imaging::ui::adjust::{Levels, LevelsEditor, LevelsPart};
use craft_imaging::ui::histogram::{ChannelColor, HistogramData};
use craft_ui::contract::{Bind, Show as _};
use craft_ui::display::{Shade, Text};
use egui::Ui;
use materialcraft_engine::core::{Node, NodeId, Value};
use materialcraft_engine::eval::NodeOutput;
use materialcraft_engine::image::{Image, Kind};
use serde_json::json;
use std::sync::Arc;

use crate::MaterialCraftApp;
use crate::edit_commit;
use crate::i18n::tr;

/// Histogram bins (one per 8-bit level)
pub const BINS: usize = 256;

/// The parameters of the five handles, in the order of [`values`] and [`PARTS`].
const IDS: [&str; 5] = ["in_low", "in_mid", "in_high", "out_low", "out_high"];

/// The editor's parts, in the order of [`IDS`].
const PARTS: [LevelsPart; 5] = [LevelsPart::InBlack, LevelsPart::Gamma, LevelsPart::InWhite, LevelsPart::OutBlack, LevelsPart::OutWhite];

/// The range the stored mid value is kept in, as a drag kept it.
const MID_RANGE: (f32, f32) = (0.01, 0.99);

/// Histograms of an image's values in 0..1, clamped: one for a gray image, else R, G and B
pub fn histogram(image: &Image) -> Vec<[u32; BINS]> {
    let channels = if image.kind() == Kind::Gray { 1 } else { 3 };
    let stride = image.channels();
    let mut histograms = vec![[0u32; BINS]; channels];
    for pixel in image.data().chunks(stride) {
        for (channel, bins) in histograms.iter_mut().enumerate() {
            let value = pixel.get(channel).copied().unwrap_or(0.0);
            let value = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
            if let Some(bin) = bins.get_mut(((value * (BINS - 1) as f32).round() as usize).min(BINS - 1)) {
                *bin = bin.saturating_add(1);
            }
        }
    }
    histograms
}

/// The five levels values of `n`: in low, in mid (relative), in high, out low, out high
pub fn values(n: &Node) -> [f32; 5] {
    let get = |id: &str, default: f32| n.params.get(id).and_then(Value::as_f32).filter(|value| value.is_finite()).unwrap_or(default);
    [get("in_low", 0.0), get("in_mid", 0.5), get("in_high", 1.0), get("out_low", 0.0), get("out_high", 1.0)]
}

/// The editor's gamma for a stored mid value: the reciprocal of the exponent the Levels node raises to
/// (`levels_fn`), so the editor's `transfer_at` draws the curve the node cooks.
fn gamma_of(mid: f32) -> f64 {
    let mid = f64::from(mid.clamp(MID_RANGE.0, MID_RANGE.1));
    if mid <= 0.5 { 9.0 - 16.0 * mid } else { 1.0 / (16.0 * mid - 7.0) }
}

/// The stored mid value of an editor gamma: the inverse of [`gamma_of`], kept in the range a drag kept it in.
fn mid_of(gamma: f64) -> f32 {
    let mid = if gamma >= 1.0 { (9.0 - gamma) / 16.0 } else { (1.0 / gamma + 7.0) / 16.0 };
    (mid as f32).clamp(MID_RANGE.0, MID_RANGE.1)
}

/// The histogram of what feeds the node's input, computed once per cooked result.
fn input_histogram(app: &mut MaterialCraftApp, ui: &Ui, node: NodeId) -> Option<Arc<HistogramData>> {
    let graph = app.session.graph().ok()?;
    let connection = graph.input_of(node, "input")?;
    let port = app.session.output_ports(connection.from).iter().position(|port| *port == connection.from_port)?;
    let result = app.session.cooked.nodes.get(&connection.from)?;
    let output = result.outputs.get(port)?;
    let key = (result.key, port);
    if let Some(data) = app.levels_histograms.get(&key) {
        return Some(data.clone());
    }
    let host_bins;
    let bins = if let NodeOutput::Device(image) = output {
        let (ctx, viewport) = (ui.ctx().clone(), ui.ctx().viewport_id());
        image.request_histogram(move || ctx.request_repaint_of(viewport));
        if image.histogram_unavailable() {
            let ctx = ui.ctx().clone();
            image.request_host(move || ctx.request_repaint_of(viewport));
            host_bins = histogram(image.ready_host()?);
            &host_bins
        } else {
            image.ready_histogram()?
        }
    } else {
        host_bins = histogram(output.ready_image()?);
        &host_bins
    };
    let data = Arc::new(match bins {
        [gray] => HistogramData::tone(&gray[..], ChannelColor::Neutral),
        [red, green, blue, ..] => HistogramData::rgb([&red[..], &green[..], &blue[..]]),
        // `histogram` gives one channel or three; anything else has nothing to plot.
        _ => return None,
    });
    // Keep only the histograms whose cooked result still exists, so the map is bounded by the live cooks.
    app.levels_histograms.retain(|(cooked, _), _| app.session.cooked.nodes.values().any(|live| live.key == *cooked));
    app.levels_histograms.insert(key, data.clone());
    Some(data)
}

/// The value of `part` in `levels`, as the node stores it.
fn part_value(levels: &Levels, part: LevelsPart) -> f32 {
    match part {
        LevelsPart::InBlack => levels.in_black as f32,
        LevelsPart::Gamma => mid_of(levels.gamma),
        LevelsPart::InWhite => levels.in_white as f32,
        LevelsPart::OutBlack => levels.out_black as f32,
        _ => levels.out_white as f32,
    }
}

/// Whether the gesture the events describe moves `part` away from `current`: an update that differs, or a commit or
/// set whose end differs from its start. A part the gesture did not touch sends nothing, so one drag does not rerun
/// the command for the other four.
fn moves(events: &EditEvents<Levels>, part: LevelsPart, current: f32) -> bool {
    let differs = |a: f32, b: f32| (a - b).abs() > 1e-6;
    events.iter().any(|event| match event {
        EditEvent::Update { value, .. } => differs(part_value(value, part), current),
        EditEvent::Commit { before, after, .. } | EditEvent::Set { before, after, .. } => match before {
            Mixed::Same(before) => differs(part_value(before, part), part_value(after, part)),
            Mixed::Mixed => differs(part_value(after, part), current),
        },
        EditEvent::Cancel { before: Some(Mixed::Same(before)), .. } => differs(part_value(before, part), current),
        _ => false,
    })
}

/// The editor for Levels node `n`
pub fn show(app: &mut MaterialCraftApp, ui: &mut Ui, n: &Node) {
    let current = values(n);
    let levels = Levels::new(f64::from(current[0]), gamma_of(current[1]), f64::from(current[2]), f64::from(current[3]), f64::from(current[4]));
    let data = input_histogram(app, ui, n.id);
    let mut editor = LevelsEditor::new(tr("Levels"), Bind::given(levels))
        .range(0.0..=1.0)
        .step(0.001)
        // Four steps of 0.001 keep the input ends 0.004 apart.
        .min_gap(4.0)
        .gamma_range(gamma_of(MID_RANGE.1)..=gamma_of(MID_RANGE.0))
        .fields(false)
        .transfer();
    // Handles of parameters driven by an input or a function are left alone
    for (part, id) in PARTS.into_iter().zip(IDS) {
        if n.bindings.contains_key(id) || n.functions.contains_key(id) {
            editor = editor.locked(part);
        }
    }
    if let Some(data) = &data {
        editor = editor.histogram(data);
    }
    let events = editor.show(ui).edit.events;
    if data.is_none() && app.session.graph().ok().and_then(|graph| graph.input_of(n.id, "input")).is_none() {
        let _ = Text::new(tr("Connect an input to see its histogram")).shade(Shade::Muted).show(ui);
    }
    // A gesture's start closes the previous undo step whichever part it moves.
    if events.iter().any(|event| matches!(event, EditEvent::Begin { .. })) {
        app.session.finish_edit();
    }
    for (part, id) in writes(n, &levels, &events) {
        let part_events = events.clone().map(|levels| part_value(&levels, part));
        let _ = edit_commit::send(app, &part_events, "graph.node.param", |value| json!({"id": n.id.0, "param": id, "value": value}));
    }
}

/// The parts the gesture moves and their parameters. `shown` is the value the editor started from, so each part is
/// compared in the editor's own representation (a stored mid of 0 shows as 0.01 and is not a move). Parameters driven by
/// an input or a function are never written: writing one would drop its function.
fn writes(n: &Node, shown: &Levels, events: &EditEvents<Levels>) -> Vec<(LevelsPart, &'static str)> {
    PARTS
        .into_iter()
        .zip(IDS)
        .filter(|(_, id)| !n.bindings.contains_key(*id) && !n.functions.contains_key(*id))
        .filter(|(part, _)| moves(events, *part, part_value(shown, *part)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use materialcraft_engine::nodes::atomic::levels_fn;

    #[test]
    fn histogram_counts_every_value_once_per_channel() {
        let gray = Image::gray(4, 4, |x, _| x as f32 / 3.0);
        let h = histogram(&gray);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].iter().sum::<u32>(), 16);
        assert_eq!((h[0][0], h[0][85], h[0][170], h[0][255]), (4, 4, 4, 4));
        let color = Image::filled(2, 2, Kind::Color, [2.0, f32::NAN, -1.0, 0.5]);
        let h = histogram(&color);
        assert_eq!(h.len(), 3);
        // Out of range and NaN values land in the end bins
        assert_eq!((h[0][255], h[1][0], h[2][0]), (4, 4, 4));
    }

    #[test]
    fn a_drag_writes_only_the_parts_it_moves() {
        use craft_behavior::value::GestureId;
        let mut node = Node::new(NodeId(1), "levels", [0.0, 0.0]);
        // A stored mid of 0 shows as 0.01: dragging output white must not write it back
        node.params.insert("in_mid".into(), Value::Float(0.0));
        let current = values(&node);
        let shown = Levels::new(f64::from(current[0]), gamma_of(current[1]), f64::from(current[2]), f64::from(current[3]), f64::from(current[4]));
        let mut dragged = shown;
        dragged.out_white = 0.7;
        let mut events = EditEvents::new();
        events.push(EditEvent::update(GestureId::new(1), dragged));
        assert_eq!(writes(&node, &shown, &events), vec![(LevelsPart::OutWhite, "out_high")]);

        // A function-driven parameter is never written, even when the gesture moves it
        node.functions.insert("out_high".into(), Default::default());
        assert!(writes(&node, &shown, &events).is_empty());
    }

    #[test]
    fn levels_curve_matches_the_engine_cook() {
        for mid in [0.1f32, 0.5, 0.9] {
            let mut node = Node::new(NodeId(1), "levels", [0.0, 0.0]);
            node.params.insert("in_mid".into(), Value::Float(mid));
            node.params.insert("in_low".into(), Value::Float(0.1));
            node.params.insert("in_high".into(), Value::Float(0.8));
            let [low, mid_value, high, out_low, out_high] = values(&node);
            let levels = Levels::new(f64::from(low), gamma_of(mid_value), f64::from(high), f64::from(out_low), f64::from(out_high));
            for step in 0..=10 {
                let x = step as f32 / 10.0;
                let drawn = levels.transfer_at(f64::from(x));
                let cooked = f64::from(levels_fn(x, low, mid_value, high, out_low, out_high));
                assert!((drawn - cooked).abs() < 1e-4, "mid {mid} at {x}: drawn {drawn}, cooked {cooked}");
            }
            assert!((mid_of(gamma_of(mid)) - mid).abs() < 1e-4);
        }
    }
}
