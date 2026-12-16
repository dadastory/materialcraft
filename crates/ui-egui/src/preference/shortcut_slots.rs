use super::shortcut_edit::ShortcutEdit as Edit;
use super::shortcut_response::ShortcutResponse as Response;
use crate::gesture::fits;
use crate::i18n::{tr, trf};
use craft_behavior::IconId;
use craft_keymap::Key;
use craft_menu::shortcuts::ChordRecorder;
use craft_ui::buttons::IconButton;
use craft_ui::contract::{Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::display::{Elide, Shade, Text};
use craft_ui::layout_components::Row;
use egui::Ui;

/// One control strip for each alternative. The plus and reset affect the whole row.
pub(super) struct ShortcutSlots<'a> {
    pub label: &'a str,
    pub keys: &'a [String],
    pub customized: bool,
    pub waiting: Option<usize>,
    pub recorded: Option<Edit>,
    pub mouse: bool,
}

impl ShortcutSlots<'_> {
    pub fn count(&self) -> usize {
        self.keys.len().max(1).max(self.waiting.map_or(0, |slot| slot + 1))
    }

    pub fn draw(&self, ui: &mut Ui, slot: usize, response: &mut Response) {
        let label = self.label;
        let edit = if slot == 0 {
            trf("Shortcut for {label}", &[("label", &label)])
        } else {
            trf("Shortcut {number} for {label}", &[("number", &(slot + 1).to_string()), ("label", &label)])
        };
        if self.waiting == Some(slot) {
            let prompt = if self.recorded == Some(Edit::TooMany) {
                "Up to 3 inputs"
            } else if self.mouse {
                "Press a button…"
            } else {
                "Press keys…"
            };
            let out = ChordRecorder::new(edit.clone(), true, tr(prompt)).sizing(Sizing::FillWidth).show(ui);
            if let Some(Edit::Pointer(input)) = self.recorded {
                response.edit = Some((slot, Edit::Pointer(input)));
            } else if let Some(&key) = out.chords.first()
                && (!self.mouse || key.mods.is_none() && matches!(key.key, Key::Backspace | Key::Delete | Key::Escape))
            {
                response.edit = Some((slot, if fits(key.mods, 1) { Edit::Key(key) } else { Edit::TooMany }));
            }
        } else if let Some(key) = self.keys.get(slot) {
            let _ = Text::new(key.clone()).elide(Elide::End).tooltip(key.clone()).show(ui);
        } else {
            let _ = Text::new("—").shade(Shade::Muted).tooltip(tr("Unassigned")).show(ui);
        }
        Row::new().show(ui, |ui, _| {
            let button = |ui: &mut Ui, icon, title: String| IconButton::new(IconId::new(icon)).label(title.clone()).tooltip(title).show(ui).clicked();
            if button(ui, "pencil", edit.clone()) {
                response.start = Some(slot);
            }
            if slot > 0 && slot < self.keys.len() {
                let remove = trf("Remove shortcut {number} for {label}", &[("number", &(slot + 1).to_string()), ("label", &label)]);
                if button(ui, "close", remove) {
                    response.edit = Some((slot, Edit::Clear));
                }
            }
            if slot == 0 {
                if !self.keys.is_empty()
                    && self.keys.len() < craft_keymap::MAX_BINDINGS
                    && button(ui, "plus", trf("Add shortcut for {label}", &[("label", &label)]))
                {
                    response.start = Some(self.keys.len());
                }
                if self.customized && button(ui, "rotate_ccw", trf("Reset shortcut for {label}", &[("label", &label)])) {
                    response.edit = Some((slot, Edit::Reset));
                }
            }
        });
    }
}
