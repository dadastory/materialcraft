use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::IconId;
use craft_theme::ControlSize;
use craft_ui::{
    bars::{Bar, BarItem, BarItems, BarKind, BreadcrumbBar, ItemDisplay},
    buttons::{IconButton, ToggleButton},
    contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _},
    display::{Shade, Text},
    layout_components::Row,
    pickers::Select,
    runtime::commands::CommandRef,
};
use materialcraft_engine::core::{DEFAULT_PARENT_SIZE, MAX_SIZE_LOG2, MIN_SIZE_LOG2};
use serde_json::json;

const ALIGN_MODES: [&str; 6] = ["left", "top", "hcenter", "vcenter", "hdistribute", "vdistribute"];

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut egui::Ui) {
    let function = app.function_editor.is_some();
    let pattern = !function && crate::pattern::active(app);
    let selection = selection(app, function, pattern);
    let center = crate::annotation::camera(app).center;
    let actions = [
        ("graph.frame.add", annotation_frame(app, &selection)),
        ("graph.comment.add", json!({})),
        ("graph.pin.add", json!({"at": [center.x as f32, center.y as f32]})),
    ];

    let mut frame_all = false;
    // Small controls: production's graph toolbars set their many icon buttons at a 24 px pitch
    Bar::new(crate::i18n::tr("Graph tools"), BarKind::Tool).control_size(ControlSize::Sm).trailing(|ui, _| trailing(app, ui, pattern)).show(ui, |ui, _| {
        let frame = IconButton::new(craft_ui::primitives::IconSpec::svg(IconId::new("corners-out"))).label(crate::i18n::tr("Frame all (F)"));
        frame_all = frame.show(ui).clicked();

        let align = ALIGN_MODES.iter().map(|mode| BarItem::new(CommandRef::with_params("graph.align", json!({"mode": mode}))));
        let snap = std::iter::once(BarItem::new(CommandRef::new("ui.graph.snapToGrid")).section(1));
        let annotations = actions.iter().map(|(id, params)| BarItem::new(CommandRef::with_params(*id, params.clone())).section(2));
        BarItems::new(align.chain(snap).chain(annotations).collect()).show(ui);
    });
    if frame_all {
        app.ui.frame_all = true;
    }

    {
        let groups = if function {
            function_items(app)
        } else if pattern {
            vec![materialcraft_engine::core::PatternNodeKind::ALL.iter().map(|kind| (kind.native_id(), None)).collect()]
        } else {
            atomic_items()
        };
        let bar = Bar::new(tr("Quick nodes"), BarKind::Tool).control_size(ControlSize::Sm);
        let bar = if function || pattern { bar } else { bar.trailing(|ui, _| parent_size(app, ui)) };
        bar.show(ui, |ui, _| {
            let items = groups.iter().enumerate().flat_map(|(section, group)| {
                group.iter().map(move |(def, text)| {
                    let item = BarItem::new(CommandRef::with_params("ui.graph.quickAdd", json!({"def": def}))).section(section as u16);
                    match text {
                        Some(text) => item.display(ItemDisplay::Text).painted(*text),
                        None => item,
                    }
                })
            });
            // Tool-sized icons, as large as the Add node menu rows' (review on #347).
            BarItems::new(items.collect()).glyphs(craft_ui::style::GlyphRole::Tool).show(ui);
        });
    }
}

fn selection(app: &MaterialCraftApp, function: bool, pattern: bool) -> Vec<u64> {
    if pattern {
        app.pattern_editor.as_ref().map(|editor| editor.selection.iter().copied().map(u64::from).collect()).unwrap_or_default()
    } else if function {
        app.function_editor.as_ref().map(|editor| editor.selection.iter().copied().map(u64::from).collect()).unwrap_or_default()
    } else {
        app.session.selection.iter().map(|id| id.0).collect()
    }
}

fn trailing(app: &mut MaterialCraftApp, ui: &mut egui::Ui, pattern: bool) {
    Row::new().show(ui, |ui, _| {
        if super::subgraph_navigation::can_return(app) {
            IconButton::command(craft_ui::primitives::IconSpec::svg(IconId::new("return_parent")), "ui.graph.parent")
                .label(crate::i18n::tr("Return to parent graph"))
                .show(ui);
            let crumbs = super::subgraph_navigation::crumbs(app);
            let picked = BreadcrumbBar::new(crate::i18n::tr("Graph path"), &crumbs).show(ui).picked;
            if let Some(steps) = picked {
                super::subgraph_navigation::back(app, steps);
            }
        }
        if pattern && app.pattern_editor.as_ref().and_then(|editor| editor.current(app)).is_some_and(|graph| graph.root.is_none()) {
            Text::new(crate::i18n::tr("Set a node as the root")).show(ui);
        }
    });
}

fn parent_size(app: &mut MaterialCraftApp, ui: &mut egui::Ui) {
    let Ok(graph) = app.session.graph() else { return };
    // A size read from a file may lie past the largest entry; it shows as the largest
    let [width, height] = graph.size.map(|level| level.min(MAX_SIZE_LOG2));
    let entries: Vec<_> = (MIN_SIZE_LOG2..=MAX_SIZE_LOG2).map(|level| Entry::new(level, (1u32 << level).to_string())).collect();
    Row::new().show(ui, |ui, _| {
        Text::new(tr("Parent size")).shade(Shade::Muted).show(ui);
        let linked = app.ui.parent_size_linked;
        let picked = Select::new(tr("Parent width"), Bind::given(width), &entries).show(ui).events;
        let _ = crate::edit_commit::send(app, &picked, "graph.size", |value| json!({"log2": [*value, if linked { *value } else { height }]}));

        let icon = |name: &'static str| craft_ui::primitives::IconSpec::svg(IconId::new(name));
        ToggleButton::new(tr("Lock parent width and height"), Bind::bound(&mut app.ui.parent_size_linked))
            .icon(icon(if linked { "lock" } else { "lock_open" }))
            .icon_only()
            .tooltip(tr("Keep the width and height the same"))
            .show(ui);
        if !linked && app.ui.parent_size_linked && width != height {
            crate::edit_commit::run_alone(app, "graph.size", json!({"log2": [width, width]}));
        }
        let picked = Select::new(tr("Parent height"), Bind::given(height), &entries).show(ui).events;
        let _ = crate::edit_commit::send(app, &picked, "graph.size", |value| json!({"log2": [if linked { *value } else { width }, *value]}));
        let reset = tr("Reset parent size to 256 × 256");
        if IconButton::new(icon("undo")).label(reset).tooltip(reset).show(ui).clicked() && [width, height] != [DEFAULT_PARENT_SIZE.ilog2(); 2] {
            crate::edit_commit::run_alone(app, "graph.size", json!({"width": DEFAULT_PARENT_SIZE, "height": DEFAULT_PARENT_SIZE}));
        }
    });
}

/// A quick node's toolbar item: its node, and the short text its button paints where it shows no icon.
type QuickItem = (&'static str, Option<&'static str>);

fn atomic_items() -> Vec<Vec<QuickItem>> {
    ATOMIC_QUICK.iter().map(|group| group.iter().map(|(def, _)| (*def, None)).collect()).collect()
}

fn function_items(app: &MaterialCraftApp) -> Vec<Vec<QuickItem>> {
    use crate::function::library::QuickFace;
    let available = crate::function::library::available_operations(app);
    let item = |(operation, face): &(&'static str, QuickFace)| {
        available.contains(operation).then_some((*operation, if let QuickFace::Text(text) = face { Some(*text) } else { None }))
    };
    crate::function::library::QUICK.iter().map(|group| group.iter().filter_map(item).collect()).collect()
}

fn annotation_frame(app: &MaterialCraftApp, selection: &[u64]) -> serde_json::Value {
    if selection.is_empty() {
        return json!({});
    }
    let picked: std::collections::HashSet<_> = selection.iter().copied().collect();
    let bounds = app.graph.rects.iter().filter(|(id, _)| picked.contains(&id.0)).fold(egui::Rect::NOTHING, |bounds, (_, rect)| bounds.union(*rect));
    if !bounds.is_finite() {
        return json!({});
    }
    let view = crate::annotation::camera(app);
    let start = view.to_doc(bounds.min);
    let size = bounds.size() / view.zoom as f32;
    json!({"rect": [start.x as f32 - 24.0, start.y as f32 - 44.0, size.x + 48.0, size.y + 68.0]})
}

/// The quick atomic nodes and their icons, by toolbar section; the command catalog reads it too.
pub(crate) const ATOMIC_QUICK: &[&[(&str, &str)]] = &[
    &[
        ("bitmap", "image"),
        ("blend", "layers"),
        ("blur", "droplet"),
        ("channels_shuffle", "shuffle"),
        ("curve", "chart_line"),
        ("directional_blur", "wind"),
        ("directional_warp", "arrows-out-line-horizontal"),
        ("distance", "ruler"),
        ("emboss", "mountains"),
        ("fx_map", "layout_grid"),
        ("gradient_dynamic", "swap_vertical"),
        ("gradient_map", "adjustment_gradient_map"),
        ("grayscale_conversion", "contrast"),
        ("hsl", "swatch_book"),
        ("levels", "adjustments"),
        ("normal", "web_colors"),
        ("pixel_processor", "code"),
        ("svg", "spline"),
        ("sharpen", "diamond"),
        ("text", "text"),
        ("transformation", "refresh"),
        ("uniform", "palette"),
        ("value_processor", "function"),
        ("warp", "waves"),
    ],
    &[("input_color", "paint_bucket"), ("input_grayscale", "sign-in"), ("input_value", "hash"), ("output", "sign-out"), ("dot", "dot-outline")],
];
