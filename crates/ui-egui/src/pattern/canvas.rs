//! The FX-Map editor's canvas: the framework node graph on an unbounded canvas, and the mapping of its events onto
//! pattern edits.

use super::PatternEditor;
use super::kind::FxMapKind;
use super::pattern_editor::{PatternWire, wires};
use crate::MaterialCraftApp;
use crate::graph::annotations;
use crate::graph::{LibraryDrag, PortHit, wire_id};
use crate::i18n::tr;
use craft_behavior::canvas::CanvasView;
use craft_behavior::kurbo::{Point, Rect as DocRect, Vec2 as DocVec};
use craft_behavior::value::EditEvent;
use craft_behavior::{Selection, SelectionModel as _};
use craft_ui::canvas::{Canvas, ViewCommands, ViewRequest, ViewTarget, canvas_space};
use craft_ui::canvas_controls::CanvasGrid;
use craft_ui::contract::{Bind, CollectionEvent, DropAt, DropKind, DropPayload, DropPlace, Props as _, Show as _, ShowCollection as _, ShowContainer as _};
use craft_ui::graph::{
    AnnotationEvent, AnnotationRect, Node, NodeEvent, NodeGraph, NodeId, NodeKind, PortLabels, PortRef, PortSide, Wire, WireEvent, wire_controls,
};
use craft_ui::runtime::env::with_env;
use egui::{Pos2, Rect, Ui, Vec2, pos2, vec2};
use materialcraft_engine::PatternEdit;
use materialcraft_engine::core::NodeId as GraphNodeId;
use materialcraft_engine::nodes::PortKind;
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// How far above a frame a fit reaches, so the frame's title shows.
const FRAME_TITLE: f32 = 32.0;

fn graph_id(id: u32) -> GraphNodeId {
    GraphNodeId(u64::from(id))
}

fn doc_rect(rect: Rect) -> DocRect {
    DocRect::new(f64::from(rect.min.x), f64::from(rect.min.y), f64::from(rect.max.x), f64::from(rect.max.y))
}

/// Screen point `at` in graph units.
fn to_graph(view: &CanvasView, at: Pos2) -> Pos2 {
    let at = view.to_doc(at);
    pos2(at.x as f32, at.y as f32)
}

/// Graph point `at` on screen.
fn to_screen(view: &CanvasView, at: Pos2) -> Pos2 {
    view.to_screen(Point::new(f64::from(at.x), f64::from(at.y)))
}

/// The editor's selection as the graph's: `NodeId(i)` is `ids[i]`, the last pick is the selection lead.
fn given_selection(selection: &[u32], positions: &HashMap<u32, usize>) -> Selection<NodeId> {
    let items: Vec<NodeId> = selection.iter().filter_map(|id| positions.get(id)).map(|&at| NodeId::new(at as u32)).collect();
    let lead = items.last().copied();
    Selection::new(items, lead, lead)
}

/// Shows the open FX-Map. Every event comes from the input its own pass applied: the framework reports a press, a
/// drag start and a release once, in the pass that took that input, the given node selection is rebuilt from
/// `editor.selection` each pass, and the queued view commands are taken, so a second pass in a frame applies nothing
/// again.
pub(crate) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let Some(mut editor) = app.pattern_editor.take() else { return };

    if let Some(graph) = editor.current(app) {
        let present: std::collections::BTreeSet<_> = graph.nodes.iter().map(|node| node.id).collect();
        editor.selection.retain(|id| present.contains(id));
    }
    canvas(app, &mut editor, ui);
    editor.inspected_node = crate::graph::node_selection::inspected(&editor.selection, editor.inspected_node);
    app.pattern_editor = Some(editor);
}

fn canvas(app: &mut MaterialCraftApp, editor: &mut PatternEditor, ui: &mut Ui) {
    if editor.current(app).is_none() {
        return;
    }
    let shown_key = crate::graph::shown_key(app, &ui.ctx().clone());
    let moving = app.graph.drag_offset(ui.ctx(), &editor.view);
    // Borrowed until the nodes' rects, kinds and wires are built; the pass's events edit the session after that.
    let Some(graph) = editor.current(app) else { return };
    let snap = app.ui.prefs.snap_to_grid && !app.graph.free_move;
    // The drawn grid is the one nodes snap to
    let step = f64::from(app.session.grid_size);
    let viewport = ui.available_rect_before_wrap();
    let pixels_per_point = ui.ctx().pixels_per_point();

    // `NodeId(i)` is `ids[i]`: one vector names the nodes for the rects, the kinds, the selection and the wires.
    let ids: Vec<u32> = graph.nodes.iter().map(|node| node.id).collect();
    // Reversed, so a repeated id keeps its first position
    let positions: HashMap<u32, usize> = ids.iter().enumerate().rev().map(|(at, id)| (*id, at)).collect();
    let index = |id: u32| positions.get(&id).map(|at| NodeId::new(*at as u32));

    // A wire whose child slot was emptied leaves the selection.
    let live: Vec<PatternWire> = wires(graph);
    let live_ids: Vec<u64> = live.iter().map(|wire| wire_id(&wire.wire)).collect();
    let live_set: HashSet<_> = live_ids.iter().copied().collect();
    editor.selected_wires.items.retain(|id| live_set.contains(id));
    let gone = |key: &Option<u64>| key.is_some_and(|key| !live_set.contains(&key));
    if gone(&editor.selected_wires.lead) || gone(&editor.selected_wires.anchor) {
        let items = std::mem::take(&mut editor.selected_wires.items);
        editor.selected_wires = Selection::new(items.clone(), items.last().copied(), items.first().copied());
    }

    if app.ui.frame_all {
        editor.queued.push(ViewRequest::Command(ViewCommands::FitOnScreen));
    }

    let selected: HashSet<_> = editor.selection.iter().copied().collect();
    let layers = annotations::layers(app);
    let (backdrops, notes, markers) = (layers.backdrops(), layers.notes(), layers.markers());
    let carried = layers.carried().map(|(contents, by)| (contents.function_nodes.iter().copied().collect::<HashSet<_>>(), by));

    // The move preview shifts the selected nodes as the commit will; a press that has not moved shifts nothing.
    let kinds: Vec<FxMapKind> = graph.nodes.iter().map(|node| FxMapKind::new(node, graph.root == Some(node.id))).collect();
    let rects: Vec<Rect> = graph
        .nodes
        .iter()
        .zip(&kinds)
        .map(|(node, kind)| {
            let mut pos = node.position;
            if let Some(by) = moving
                && selected.contains(&node.id)
            {
                pos = materialcraft_engine::graph_grid::translate(pos, by.into(), app.session.snap_grid(snap));
            }
            let rect = kind.rect(pos);
            match &carried {
                Some((nodes, by)) if nodes.contains(&node.id) => rect.translate(*by),
                _ => rect,
            }
        })
        .collect();
    let graph_wires: Vec<Wire> = live
        .iter()
        .zip(&live_ids)
        .filter_map(|(wire, id)| Some(Wire::new(*id, PortRef::new(index(wire.parent)?, 1 + wire.slot), PortRef::new(index(wire.child)?, 0))))
        .collect();

    // Fit on Screen frames every node and every frame with its title; Fit Layers the selection, else every node.
    let frames = graph
        .annotations
        .frames
        .iter()
        .map(|frame| Rect::from_min_size(pos2(frame.rect[0], frame.rect[1] - FRAME_TITLE), vec2(frame.rect[2], frame.rect[3] + FRAME_TITLE)));
    let all = rects.iter().copied().chain(frames).fold(Rect::NOTHING, Rect::union);
    app.ui.frame_all = false;
    let extent = doc_rect(if all.is_positive() { all } else { Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0)) });
    let chosen =
        rects.iter().zip(&ids).filter(|(_, id)| editor.selection.is_empty() || selected.contains(id)).fold(Rect::NOTHING, |all, (rect, _)| all.union(*rect));
    let chosen = chosen.is_positive().then(|| doc_rect(chosen));
    let layer_bounds = || chosen;

    let given = given_selection(&editor.selection, &positions);
    let queued = std::mem::take(&mut editor.queued);
    let navigation = crate::canvas_navigation::graph_navigation(ui.ctx(), app.ui.prefs.invert_zoom);
    let source = crate::graph::CanvasNodes(ids.len());
    // Space and, with the preference, Tab open the node search (the graph's commands), as in production.
    let tab_search = app.ui.prefs.tab_opens_node_search && crate::graph::pointer_over_canvas(app, ui.ctx());
    let annotation = layers.selected;
    let start_view = crate::state::graph_view(editor.view);
    let kind_refs: Vec<&dyn NodeKind<()>> = kinds.iter().map(|kind| kind as &dyn NodeKind<()>).collect();
    let swept = app.graph.screen_marquee(ui.ctx(), editor.view.zoom, editor.selection.iter().copied().map(graph_id), Some(&editor.selected_wires));
    let wire_selection = &mut editor.selected_wires;
    let mut shown = None;
    // The editor is an instance of the graph scope around its canvas, as the 2D view is of its own: the graph keys
    // reach the canvas when it has the keyboard, as an opened graph does, and the node graph inside it.
    let _ = craft_ui::layout_components::Stack::new().fill().command_scope(crate::commands::GRAPH_SCOPE).show(ui, |ui, _| {
        shown = Some(with_env(
            ui,
            |scope| {
                scope.values.set(crate::state::graph_zoom(pixels_per_point, viewport));
            },
            |ui| {
                Canvas::new(tr("FX-Map graph"))
                    .document(ViewTarget::unbounded(extent).fit_ceiling(1.5 * f64::from(pixels_per_point)))
                    .layer_bounds(&layer_bounds)
                    .queued(&queued)
                    .navigation(navigation)
                    .focus_on_show(shown_key)
                    .keeps_tab(tab_search)
                    .ground(crate::graph::canvas::ground(ui))
                    .view(start_view)
                    .show(ui, |ui, body| {
                        let space = canvas_space(&body.env)?;
                        let mut nodes = NodeGraph::new(&rects, &kind_refs, &graph_wires)
                            .label(tr("FX-Map nodes"))
                            .command_scope(crate::graph::editor_target::EditorTarget::Pattern.node_scope())
                            .space(craft_ui::contract::SpaceAction::None)
                            .keeps_tab(tab_search)
                            .allow_empty(true)
                            .selection(Bind::given(given.clone()))
                            .wire_selection(Bind::bound(&mut *wire_selection))
                            .port_labels(PortLabels::Outside)
                            .backdrops(&backdrops)
                            .notes(&notes)
                            .markers(&markers)
                            .annotation_selection(Bind::given(annotation))
                            .takes_drop(DropKind::new::<LibraryDrag>(DropPlace::Spot, |_, _| true));
                        nodes = nodes.zoom(crate::state::graph_transform(&space.view));
                        let response = nodes.show_items(ui, &source, &mut |key, _| Node::new(*key, kind_refs[key.0 as usize]));
                        // In the picture slot, under the nodes.
                        let _ = CanvasGrid::new(tr("Grid"))
                            .spacing(DocVec::new(step, step))
                            .color(crate::graph::canvas::grid_ink(ui))
                            .picture()
                            .show_at(ui, body.rect);
                        Some((response, space.view))
                    })
            },
        ));
    });
    let Some(shown) = shown else { return };
    editor.view = crate::state::graph_view(shown.output.view.unwrap_or(start_view));
    let Some(Some((response, view))) = shown.inner else { return };

    let mut selection = given;
    for event in &response.collection.events {
        match event {
            CollectionEvent::Selection { change, .. } => {
                selection.apply(change.clone());
                editor.selection = selection.items.iter().filter_map(|node| ids.get(node.0 as usize)).copied().collect();
            }
            CollectionEvent::Move(edit) => moved(app, editor, edit, snap),
            CollectionEvent::Item(key, event) => match event {
                // The output end is the parent's slot and the input end the child, whichever end the drag started on.
                NodeEvent::Wired { from, to, .. } => {
                    let (Some(&parent), Some(&child)) = (ids.get(from.node.0 as usize), ids.get(to.node.0 as usize)) else { continue };
                    let Some(slot) = kinds.get(from.node.0 as usize).and_then(|kind| kind.port_slot(from.port)) else { continue };
                    editor.edit(app, PatternEdit::Connect { parent, slot, child }, false);
                }
                // Alt-click on a port empties it: a slot loses its child, the input leaves every parent.
                NodeEvent::Clicked { port: Some(port), mods, .. }
                    if crate::gesture::Gesture::Disconnect.matches(
                        &app.ui.prefs,
                        craft_ui::runtime::windows::os_of(ui.ctx()),
                        app.pointer_press.graph_input(*mods),
                    ) =>
                {
                    let (Some(&node), Some(kind)) = (ids.get(key.0 as usize), kinds.get(key.0 as usize)) else { continue };
                    editor.edit(app, PatternEdit::Disconnect { node, slot: kind.port_slot(*port) }, false);
                }
                _ => {}
            },
            CollectionEvent::Dropped { at: DropAt::Spot { at, .. }, payload, .. } => dropped(app, editor, payload, *at, app.ui.prefs.snap_to_grid),
            CollectionEvent::EmptyContextMenu { at, .. } => editor.open_menu(to_graph(&view, *at)),
            CollectionEvent::ContextMenu(request) => editor.open_menu(to_graph(&view, request.at)),
            _ => {}
        }
    }

    annotations::apply(app, &response.annotations);
    for event in &response.annotations {
        match event {
            // One selection at a time: an annotation picked clears the nodes and the wires.
            AnnotationEvent::Selected(Some(_)) => {
                editor.selection.clear();
                editor.selected_wires = Selection::default();
            }
            AnnotationEvent::ContextMenu { at, .. } => editor.open_menu(to_graph(&view, *at)),
            _ => {}
        }
    }

    if let Some((selected, wires)) = swept {
        editor.selection = selected.into_iter().filter_map(|id| u32::try_from(id.0).ok()).collect();
        editor.selected_wires = wires;
    }
    publish(app, &positions, &kinds, &ids, &rects, &live, &view, &response.annotation_rects);
    for event in &response.wires {
        if let WireEvent::ContextMenu { wire, at, .. } = *event
            && let Some(link) = live.iter().zip(&live_ids).find(|(_, id)| **id == wire)
        {
            editor.menu_at = to_graph(&view, at);
            editor.menu_open = false;
            editor.menu_wire = Some(link.0.wire.clone());
        }
    }
    if let Some(wire) = &editor.menu_wire {
        let target = materialcraft_engine::SelectionTarget::Pattern(editor.node);
        crate::graph::wire_actions::wire_menu(app, ui, &response.collection.response, wire, editor.menu_at, &editor.selected_wire_refs(app), Some(&target));
        return;
    }
    // A menu Space opened has no request this pass: it opens at its graph point.
    let pointer = Some(to_screen(&view, editor.menu_at));
    super::context_menu::show(app, editor, ui, &response, pointer);
}

/// A node move: the update previews the offset, the commit moves the selection by it; a press with no drag moves
/// nothing, as the offset stays under half a unit.
fn moved(app: &mut MaterialCraftApp, editor: &mut PatternEditor, edit: &EditEvent<Vec2>, snap: bool) {
    match edit {
        EditEvent::Update { value, .. } => app.graph.node_move = Some(*value),
        EditEvent::Commit { after: by, .. } | EditEvent::Set { after: by, .. } => {
            app.graph.node_move = None;
            if by.length() > 0.5 && !editor.selection.is_empty() {
                editor.edit(app, PatternEdit::Move { ids: editor.selection.clone(), by: (*by).into(), snap }, false);
            }
        }
        EditEvent::Cancel { .. } => app.graph.node_move = None,
        _ => {}
    }
}

/// A library entry dropped at graph point `at`: the new node is selected, unless the entry is an annotation, which
/// holds the selection alone.
fn dropped(app: &mut MaterialCraftApp, editor: &mut PatternEditor, payload: &DropPayload, at: Pos2, snap: bool) {
    let Some(entry) = payload.get::<LibraryDrag>() else { return };
    let Some(result) = app.run("library.add", json!({"entry": entry.0, "at": [at.x, at.y], "snapToGrid": snap})) else { return };
    let new_id = result.get("result").and_then(|result| result.get("id")).and_then(serde_json::Value::as_u64).and_then(|id| u32::try_from(id).ok());
    editor.selection = if app.session.annotation_selection.is_some() { Vec::new() } else { new_id.into_iter().collect() };
    editor.selected_wires = Selection::default();
}

/// Stores what the pass drew, in screen points, for `ui.inspect` and scripted input.
fn publish(
    app: &mut MaterialCraftApp,
    positions: &std::collections::HashMap<u32, usize>,
    kinds: &[FxMapKind],
    ids: &[u32],
    rects: &[Rect],
    live: &[PatternWire],
    view: &CanvasView,
    annotation_rects: &[AnnotationRect],
) {
    let port_at = |at: usize, port: usize| rects.get(at).zip(kinds.get(at)).map(|(rect, kind)| rect.min + kind.port_offset(port, rect.size()));
    let screen_rects =
        ids.iter().zip(rects).map(|(id, rect)| (graph_id(*id), Rect::from_min_max(to_screen(view, rect.min), to_screen(view, rect.max)))).collect();
    let mut ports = Vec::new();
    for (at, (id, kind)) in ids.iter().zip(kinds).enumerate() {
        for port in 0..kind.port_count() {
            let Some(pos) = port_at(at, port) else { continue };
            ports.push(PortHit {
                node: graph_id(*id),
                output: kind.port_slot(port).is_some(),
                port: kind.port_id(port),
                label: kind.port_name(port),
                pos: to_screen(view, pos),
                kind: PortKind::Any,
            });
        }
    }
    let at_of = |id: u32| positions.get(&id).copied();
    let wires = live
        .iter()
        .filter_map(|wire| {
            let start = port_at(at_of(wire.parent)?, 1 + wire.slot)?;
            let end = port_at(at_of(wire.child)?, 0)?;
            Some((wire.wire.clone(), wire_controls(start, PortSide::Bottom, end, PortSide::Top).map(|point| to_screen(view, point))))
        })
        .collect();
    app.graph.publish(view.rect, screen_rects, ports, wires, annotations::screen_rects(annotation_rects));
}
