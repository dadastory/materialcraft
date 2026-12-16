use craft_ui::contract::ShowContainer as _;
use craft_ui::runtime::memory::SaveKey;
use craft_ui::sections::{HeaderStrength, Section};
use egui::Ui;

/// A collapsible section that starts open. The open state is remembered per section kind (`id`), not per target.
/// `title` arrives translated.
pub(crate) fn section(ui: &mut Ui, id: &str, title: &str, body: impl FnMut(&mut Ui)) {
    shown(ui, id, title, true, body);
}

/// A section that starts closed; otherwise as `section`.
pub(crate) fn section_closed(ui: &mut Ui, id: &str, title: &str, body: impl FnMut(&mut Ui)) {
    shown(ui, id, title, false, body);
}

fn shown(ui: &mut Ui, id: &str, title: &str, open: bool, mut body: impl FnMut(&mut Ui)) {
    let _ = Section::new(title.to_owned())
        .strength(HeaderStrength::Band)
        .initially_open(open)
        .remember(SaveKey::named(format!("materialcraft.properties.{id}")))
        .show(ui, |ui, _| body(ui));
}
