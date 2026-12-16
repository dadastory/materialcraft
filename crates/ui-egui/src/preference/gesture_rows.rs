//! Pointer events for the preferences recorder are consumed before widgets see the click.
//! The draft has the same per-alternative editing model as application and node shortcuts.

use super::shortcut_edit::ShortcutEdit as Edit;
use super::shortcut_response::ShortcutResponse as Response;
use super::shortcut_slots::ShortcutSlots as Slots;
use super::shortcut_tab::ShortcutTab;
use craft_behavior::ColumnWidth;
use craft_keymap::{Key, Mods, Platform};
use craft_ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Elide, Shade, Text};
use craft_ui::layout_components::Grid;
use craft_ui::style::TypeRole;
use egui::{Event, Ui};

use super::preferences_state::State;
use crate::gesture::{Button, Gesture, Pointer, fits};
use crate::i18n::tr;

pub(super) type Capture = (String, usize);

pub(crate) fn record(app: &mut crate::MaterialCraftApp, ctx: &egui::Context, raw: &mut egui::RawInput) {
    let state = &mut app.ui.preferences;
    let mut recording = app.ui.windows.preferences && state.capturing.is_some();
    if !recording && app.recorded_button.is_none() {
        return;
    }
    let platform = craft_ui::runtime::windows::os_of(ctx);
    let mut held = ctx.input(|input| input.keys_down.clone());
    for event in &mut raw.events {
        match event {
            Event::Key { key, pressed, .. } => {
                if *pressed {
                    held.insert(*key);
                } else {
                    held.remove(key);
                }
            }
            Event::PointerButton { button, pressed, modifiers, pos } => {
                if recording
                    && *pressed
                    && let Some(input) = Button::from_egui(*button)
                {
                    let mods = Mods::from_egui(modifiers, platform);
                    // Native modifier keys are already counted in the flags
                    let mut keys = held.iter().filter_map(|key| Key::from_egui(*key));
                    let key = keys.next();
                    let pointer = Pointer { button: input, mods, key };

                    // Let a plain click cancel command capture and reach the control under it
                    if state.shortcut_tab != ShortcutTab::Mouse && pointer == Pointer::plain(Button::Left) {
                        state.capturing = None;
                        state.recorded = None;
                        recording = false;
                        continue;
                    }

                    state.recorded =
                        Some(if keys.next().is_none() && fits(mods, 1 + usize::from(key.is_some())) { Edit::Pointer(pointer) } else { Edit::TooMany });
                    app.recorded_button = Some(*button);
                }
                if app.recorded_button == Some(*button) {
                    if !*pressed {
                        app.recorded_button = None;
                    }
                    *event = Event::PointerMoved(*pos);
                }
            }
            // The two native trackpad events are meaningful only on their respective graph rows
            Event::Zoom(_) if recording && state.capturing.as_ref().is_some_and(|(id, _)| id == Gesture::Zoom.label()) => {
                state.recorded = Some(Edit::Pointer(Pointer::plain(Button::Pinch)));
                *event = Event::Zoom(1.0);
            }
            Event::MouseWheel { source: egui::MouseWheelSource::Trackpad, delta, .. }
                if recording && state.capturing.as_ref().is_some_and(|(id, _)| id == Gesture::Pan.label()) && *delta != egui::Vec2::ZERO =>
            {
                state.recorded = Some(Edit::Pointer(Pointer::plain(Button::Scroll)));
                *delta = egui::Vec2::ZERO;
            }
            Event::WindowFocused(false) => app.recorded_button = None,
            _ => {}
        }
    }
}

pub(super) fn rows(ui: &mut Ui, state: &mut State, platform: Platform) -> bool {
    const COLUMNS: [ColumnWidth; 3] = [ColumnWidth::fill(3.6), ColumnWidth::fill(2.0), ColumnWidth::fill(1.1)];
    let Some(draft) = &mut state.draft else { return false };
    let prefs = &mut draft.prefs;
    let search = state.shortcut_search.to_lowercase();
    let filter = state.shortcut_key_search.to_lowercase();
    let mut changed = false;
    let mut found = false;
    for (group, actions) in Gesture::GROUPS {
        let mut first = true;
        for &action in actions {
            let keys = action.bindings(prefs).iter().map(|key| key.display(platform)).collect::<Vec<_>>();
            let name = tr(action.label());
            if state.only_assigned && keys.is_empty()
                || !search.is_empty() && ![name, tr(group)].iter().any(|s| s.to_lowercase().contains(&search))
                || !filter.is_empty() && !keys.iter().any(|key| key.to_lowercase().contains(&filter))
            {
                continue;
            }
            if first {
                first = false;
                found = true;
                Grid::new(&COLUMNS).fill_width().id_salt(group).show(ui, |ui, _| {
                    for title in [tr(group).to_uppercase(), tr("SHORTCUT").into()] {
                        let _ = Text::new(title).role(TypeRole::BodyStrong).show(ui);
                    }
                });
            }
            let waiting = state.capturing.as_ref().filter(|(id, _)| id == action.label()).map(|(_, slot)| *slot);
            let slots = Slots { label: name, keys: &keys, customized: prefs.gestures.contains_key(&action), waiting, recorded: state.recorded, mouse: true };
            let mut response = Response::default();
            for slot in 0..slots.count() {
                Grid::new(&COLUMNS).fill_width().id_salt((action, slot)).show(ui, |ui, _| {
                    let _ = Text::new(if slot == 0 { name } else { "" }).elide(Elide::End).tooltip(name).show(ui);
                    slots.draw(ui, slot, &mut response);
                });
            }
            if let Some(slot) = response.start {
                state.capturing = Some((action.label().into(), slot));
                state.recorded = None;
            }
            if let Some((slot, edit)) = response.edit {
                state.capturing = None;
                state.recorded = None;
                match edit {
                    Edit::Reset => action.reset(prefs, platform),
                    Edit::Key(key) if key.key == Key::Escape => continue,
                    Edit::Key(_) | Edit::Clear => action.assign(prefs, platform, slot, None),
                    Edit::Pointer(input) => action.assign(prefs, platform, slot, Some(input)),
                    Edit::TooMany => continue,
                }
                changed = true;
            }
        }
    }
    if !found {
        let _ = Text::new(tr("No matching shortcuts")).shade(Shade::Muted).show(ui);
    }
    changed
}
