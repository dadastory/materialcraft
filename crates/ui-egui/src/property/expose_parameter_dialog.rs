use crate::{MaterialCraftApp, i18n::tr};
use craft_ui::buttons::Button;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::dialog::HeldAnswer;
use craft_ui::display::{Shade, Text};
use craft_ui::form::{Field, FieldGroup, Help};
use craft_ui::patterns::form_dialogs::FormDialog;
use craft_ui::pickers::{ComboBox, Select};
use craft_ui::text::{NumberField, TextField};
use materialcraft_engine::{
    GraphTarget,
    core::{ExposedParameter, NodeId, ParameterEditor, Value, ValueType},
};
use serde_json::json;

/// The values the dialog edits; `FormDialog` needs a `Default`, which an exposed input has no meaning for.
#[derive(Clone, PartialEq)]
struct ExposeDraft(ExposedParameter);

impl Default for ExposeDraft {
    fn default() -> Self {
        Self(ExposedParameter {
            id: String::new(),
            label: String::new(),
            group: String::new(),
            default: Value::Float(0.0),
            description: String::new(),
            editor: None,
            clamp: false,
            step: None,
            min: 0.0,
            max: 1.0,
            options: Vec::new(),
            connectable: false,
        })
    }
}

pub(crate) struct ExposeParameterDialog {
    target: GraphTarget,
    node: NodeId,
    parameter: String,
    draft: ExposeDraft,
    held: HeldAnswer<ExposeDraft>,
}

impl ExposeParameterDialog {
    pub(super) fn open(app: &mut MaterialCraftApp, node: NodeId, parameter: &str, label: &str, value: Option<&Value>) {
        let Some(draft) = app.run("graph.exposed.prepare", json!({"label": label, "default": value, "bind": {"node": node, "param": parameter}})) else {
            return;
        };

        let Ok(mut input) = serde_json::from_value::<ExposedParameter>(draft) else {
            return;
        };

        input.step = Some(input.step());
        app.expose_parameter_dialog =
            Some(Self { target: GraphTarget::active(&app.session), node, parameter: parameter.into(), draft: ExposeDraft(input), held: HeldAnswer::new() });
    }

    /// Sets the draft's fields; `None` leaves a field as the draft has it.
    pub(crate) fn preset_fields(&mut self, identifier: Option<&str>, label: Option<&str>, group: Option<&str>, description: Option<&str>) {
        let input = &mut self.draft.0;
        for (field, value) in [(&mut input.id, identifier), (&mut input.label, label), (&mut input.group, group), (&mut input.description, description)] {
            if let Some(value) = value {
                *field = value.into();
            }
        }
    }

    pub(crate) fn show(app: &mut MaterialCraftApp, ui: &mut egui::Ui) {
        let Some(dialog) = app.expose_parameter_dialog.take() else {
            return;
        };

        // Commands can switch documents while a UI dialog is open
        if dialog.target != GraphTarget::active(&app.session) || dialog.target.get(&app.session).is_err() {
            return;
        }

        let Self { target, node, parameter, mut draft, mut held } = dialog;
        let issue = validation(&draft.0, app);
        let mut form = FormDialog::new(tr("Expose Parameter"), Bind::bound(&mut draft)).held(&mut held).ok_enabled(issue.is_none());
        if let Some((_, message)) = issue {
            // A rule whose field is hidden still explains the disabled OK.
            form = form.ok_reason(tr(message));
        }
        let output = form.show(ui, |ui, _, draft| {
            fields(app, ui, &mut draft.0);
            validation(&draft.0, app).is_none()
        });
        if output.closed.is_some() {
            return;
        }

        if let Some(filed) = held.take() {
            let mut parameters = json!(filed.0);
            parameters["bind"] = json!({"node": node, "param": parameter});
            if app.run("graph.exposed.add", parameters).is_some() {
                held.answer(Ok(()));
                if held.finish().is_some() {
                    return;
                }
            } else {
                // `app.run` already toasted the engine's reason.
                held.refuse(tr("The input could not be added.").into(), filed);
            }
        }

        app.expose_parameter_dialog = Some(Self { target, node, parameter, draft, held });
    }
}

/// A field row labelled `label`, with the validation message under it when the message belongs to it.
fn row(label: &'static str, issue: Option<(&'static str, &'static str)>) -> Field<'static> {
    let field = Field::new(tr(label));
    match issue {
        Some((name, message)) if name == label => field.help(Help::Status(craft_theme::variant::Tone::Bad, tr(message).into())),
        _ => field,
    }
}

fn fields(app: &mut MaterialCraftApp, ui: &mut egui::Ui, input: &mut ExposedParameter) {
    let issue = validation(input, app);
    let groups: std::collections::BTreeSet<String> =
        app.session.graph().into_iter().flat_map(|graph| &graph.exposed).map(|exposed| exposed.group.clone()).filter(|group| !group.is_empty()).collect();
    let mut group_entries = vec![Entry::new(String::new(), tr("None"))];
    group_entries.extend(groups.into_iter().map(|group| Entry::new(group.clone(), group)));
    let editor = input.editor();
    let with_limits = matches!(editor, ParameterEditor::Slider | ParameterEditor::Input | ParameterEditor::Color);

    let _ = FieldGroup::new(tr("Expose Parameter")).show(ui, |ui, _| {
        let _ = row("Identifier", issue).show(ui, |ui, _| {
            let _ = TextField::new(tr("Identifier"), Bind::bound(&mut input.id)).show(ui);
        });
        let _ = row("Label", issue).show(ui, |ui, _| {
            let _ = TextField::new(tr("Label"), Bind::bound(&mut input.label)).show(ui);
        });
        let _ = row("Group", issue).show(ui, |ui, _| {
            let _ = ComboBox::new(tr("Group"), Bind::bound(&mut input.group), &group_entries).show(ui);
        });
        let _ = row("Description", issue).show(ui, |ui, _| {
            let _ = TextField::new(tr("Description"), Bind::bound(&mut input.description)).lines(4).show(ui);
        });
        let _ = row("Type", issue).show(ui, |ui, _| {
            let _ = Button::new(ValueType::of(&input.default).map_or("Value", ValueType::label)).enabled(false).show(ui);
        });
        let _ = row("Editor", issue).show(ui, |ui, _| {
            let choices: Vec<_> = ParameterEditor::choices(&input.default).iter().map(|choice| Entry::new(*choice, tr(choice.label()))).collect();
            let mut picked = editor;
            let _ = Select::new(tr("Editor"), Bind::bound(&mut picked), &choices).show(ui);
            if picked != editor {
                input.editor = Some(picked);
            }
        });
        let _ = row("Default", issue).show(ui, |ui, _| {
            let mut preview = input.clone();
            preview.label = tr("Default").into();
            preview.clamp = false;
            let mut landed = None;
            super::input::input_editor(app, ui, &preview, &input.default, false, &mut |_| {}, |_, events| landed = events.value().cloned());
            if let Some(value) = landed.and_then(|landed| input.default.coerce_json(&json!(landed))) {
                input.default = value;
            }
        });
        if with_limits {
            for (label, limit) in [("Min", &mut input.min), ("Max", &mut input.max)] {
                let _ = row(label, issue).show(ui, |ui, _| {
                    let mut typed = Some(f64::from(*limit));
                    let _ = NumberField::new(tr(label), Bind::bound(&mut typed)).show(ui);
                    if let Some(typed) = typed {
                        *limit = typed as f32;
                    }
                });
            }
            let _ = row("Clamp", issue).show(ui, |ui, _| {
                let _ = Checkbox::new(Bind::bound(&mut input.clamp)).label(tr("Limit values to Min and Max")).show(ui);
            });
            let _ = row("Step", issue).show(ui, |ui, _| {
                let mut typed = Some(f64::from(*input.step.get_or_insert(0.01)));
                let _ = NumberField::new(tr("Step"), Bind::bound(&mut typed)).step(0.01).commit_decimals(6).max_decimals(6).show(ui);
                if let Some(typed) = typed {
                    input.step = Some(typed as f32);
                }
            });
        }
    });
    let _ = Text::new(tr("Changes take effect when the graph input is created.")).shade(Shade::Muted).italic().show(ui);
}

/// The first rule `input` breaks: the field it belongs to and the message.
fn validation(input: &ExposedParameter, app: &MaterialCraftApp) -> Option<(&'static str, &'static str)> {
    let identifier = input.id.trim();
    if identifier.is_empty() || !identifier.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
        return Some(("Identifier", "Use letters, digits and underscores for the identifier."));
    }

    if app.session.graph().is_ok_and(|graph| graph.exposed.iter().any(|exposed| exposed.id == identifier)) {
        return Some(("Identifier", "An input already uses this identifier."));
    }

    if !input.min.is_finite() || !input.max.is_finite() || input.min > input.max {
        return Some(("Max", "Min must not exceed Max."));
    }

    if input.step.is_some_and(|step| !step.is_finite() || step <= 0.0) {
        return Some(("Step", "Step must be greater than zero."));
    }

    None
}
