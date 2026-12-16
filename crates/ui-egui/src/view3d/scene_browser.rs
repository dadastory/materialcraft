//! The scene browser beside the 3D view: what the scene holds. A click on the mesh selects it, a
//! click on anything else shows it in the Properties panel

use craft_behavior::{DisplayOrder, IconId, ItemSource, Selection};
use craft_ui::contract::{ActivateOn, Bind, CollectionEvent, RowHeight, SelectMode, Show as _, ShowCollection as _, ShowContainer as _};
use craft_ui::display::Text;
use craft_ui::layout_components::Stack;
use craft_ui::list::{List, ListRow};
use craft_ui::style::TypeRole;
use egui::Ui;

use super::Subject;
use crate::MaterialCraftApp;
use crate::i18n::tr;

/// The number of rows of the scene: the mesh, the material, three lights, the camera and the environment.
const ROWS: usize = 7;

/// The scene's rows, keyed by position.
struct Rows;

impl DisplayOrder<usize> for Rows {
    fn len(&self) -> usize {
        ROWS
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < ROWS).then_some(*key)
    }
}

impl ItemSource<usize> for Rows {}

pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let inspected = super::inspected(app);
    let shader = tr(app.session.view3d.shader.label());
    // Icon, name and the part a click shows in the Properties panel; the mesh has none, a click selects it.
    let rows: [(&'static str, String, Option<Subject>); ROWS] = [
        ("cube", super::scene_label(app), None),
        ("palette", format!("{} ({shader})", tr("Default")), Some(Subject::Material)),
        ("lightbulb", tr("Ambient Light").to_string(), Some(Subject::Lights)),
        ("lightbulb", tr("Point Light 1").to_string(), Some(Subject::Lights)),
        ("lightbulb", tr("Point Light 2").to_string(), Some(Subject::Lights)),
        ("video-camera", tr("Camera").to_string(), Some(Subject::Camera)),
        ("globe-hemisphere-west", tr("Environment").to_string(), Some(Subject::Environment)),
    ];
    let selected: Vec<usize> = (0..ROWS)
        .filter(|&at| match rows[at].2 {
            None => app.view3d.selected,
            Some(subject) => inspected == Some(subject),
        })
        .collect();

    let selection = Selection::new(selected, None, None);
    let mut activated = Vec::new();
    let _ = Stack::new().show(ui, |ui, _| {
        Text::new(tr("Scene")).role(TypeRole::Caption).show(ui);
        let out = List::<usize>::new("Scene")
            .select(SelectMode::Multi)
            .activate(ActivateOn::Click)
            .row_height(RowHeight::Text)
            .selection(Bind::given(selection.clone()))
            .show_items(ui, &Rows, &mut |key, _| ListRow::new(rows[*key].1.clone()).icon(IconId::new(rows[*key].0).into()));
        for event in &out.events {
            if let CollectionEvent::Activate(key) = event {
                activated.push(*key);
            }
        }
    });

    for key in activated {
        match rows[key].2 {
            None => app.view3d.selected = !app.view3d.selected,
            Some(subject) => super::inspect(app, subject),
        }
    }
}
