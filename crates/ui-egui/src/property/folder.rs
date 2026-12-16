use super::section;
use crate::edit_commit::commit_only;
use crate::{MaterialCraftApp, i18n::tr};
use craft_ui::contract::{Bind, FieldLayout, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::form::Field;
use craft_ui::text::TextField;
use egui::Ui;
use serde_json::json;

/// The attributes of the folder `path` of package `document`: its identifier and description. A rename re-inspects
/// the folder under its new path.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, document: u64, path: &str) {
    let Ok(package) = app.session.package(document) else { return };
    let identifier = path.rsplit('/').next().unwrap_or(path).to_string();
    let description = package.folder_descriptions.get(path).cloned().unwrap_or_default();
    let locked = path.eq_ignore_ascii_case("Resources");

    section(ui, "folder-attributes", tr("Attributes"), |ui| {
        for (key, label, current) in [("identifier", "Identifier", identifier.clone()), ("description", "Description", description.clone())] {
            let _ = Field::new(tr(label)).layout(FieldLayout::Above).id_salt(key).show(ui, |ui, _| {
                let mut field = TextField::new(tr(label), Bind::given(current.clone())).sizing(Sizing::FillWidth).enabled(key != "identifier" || !locked);
                if key == "description" {
                    field = field.lines(6);
                }
                let events = field.show(ui).events;
                let result = commit_only(app, &events, "folder.attributes", |text| json!({"document": document, "folder": path, key: text}));
                if let Some(renamed) = result.as_ref().and_then(|result| result.get("folder")).and_then(|folder| folder.as_str()) {
                    app.inspected_folder = Some((document, renamed.to_string()));
                    app.ui.explorer.selected = Some(crate::explorer::ExplorerTarget::Folder { document, path: renamed.to_string() });
                }
            });
        }
    });
}
