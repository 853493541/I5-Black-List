//! The page's and the card's Slint models, from [`super::rows`] and [`super::setup`].

use std::rc::Rc;

use slint::{ModelRc, SharedString, VecModel};

use super::rows::{self, SettingsState, SECTIONS};
use super::setup::{SetupModel, State, STEPS};
use crate::{RowData, SectionData, SettingsPreview, SetupWindow, StepData};

pub fn sections() -> ModelRc<SectionData> {
    let list: Vec<SectionData> =
        SECTIONS.iter().map(|(key, title, icon)| SectionData { key: (*key).into(), title: (*title).into(), icon: (*icon).into() }).collect();
    ModelRc::from(Rc::new(VecModel::from(list)))
}

/// One section's rows for `general-rows`, `help-rows` or `about-rows`.
pub fn rows(state: &SettingsState, section: &str) -> ModelRc<RowData> {
    let rows = rows::rows(state, section);
    // Enter in the catalog goes on to the first control that takes the focus (_enter_settings_section).
    let lead = rows.iter().position(|row| row.enabled);
    let list: Vec<RowData> = rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| RowData {
            lead: Some(index) == lead,
            section: row.section.into(),
            first: row.first,
            key: row.key.into(),
            name: row.name.into(),
            description: row.description.into(),
            kind: row.kind.into(),
            choices: ModelRc::from(Rc::new(VecModel::from(row.choices.into_iter().map(SharedString::from).collect::<Vec<_>>()))),
            value: row.value.into(),
            label: row.label.into(),
            note: row.note.into(),
            note_warn: row.note_warn,
            enabled: row.enabled,
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(list)))
}

/// The page alone in its preview window.
pub fn show_settings(window: &SettingsPreview, state: &SettingsState) {
    window.set_sections(sections());
    window.set_general_rows(rows(state, "general"));
    window.set_help_rows(rows(state, "help"));
    window.set_about_rows(rows(state, "about"));
}

/// The page inside the main window. The rows already shown are changed in place, so a control the keys are on
/// keeps the focus as its row changes (a dropdown stepped by ↓, as v1.0.1's widgets stayed).
pub fn show_settings_main(window: &crate::MainWindow, state: &SettingsState) {
    use slint::Model;
    if window.get_settings_sections().row_count() == 0 {
        window.set_settings_sections(sections());
    }
    let general = in_place(window.get_settings_general_rows(), rows(state, "general"));
    if let Some(fresh) = general {
        window.set_settings_general_rows(fresh);
    }
    if let Some(fresh) = in_place(window.get_settings_help_rows(), rows(state, "help")) {
        window.set_settings_help_rows(fresh);
    }
    if let Some(fresh) = in_place(window.get_settings_about_rows(), rows(state, "about")) {
        window.set_settings_about_rows(fresh);
    }
}

/// `fresh` written over `shown` row by row where both hold the same rows (only those that changed); otherwise
/// `fresh`, for the caller to set.
pub fn in_place(shown: ModelRc<RowData>, fresh: ModelRc<RowData>) -> Option<ModelRc<RowData>> {
    use slint::Model;
    let Some(model) = shown.as_any().downcast_ref::<VecModel<RowData>>() else { return Some(fresh) };
    let same_rows = model.row_count() == fresh.row_count() && model.iter().zip(fresh.iter()).all(|(old, new)| old.key == new.key);
    if !same_rows {
        return Some(fresh);
    }
    for (index, mut row) in fresh.iter().enumerate() {
        let old = model.row_data(index)?;
        // The same choices keep their model, so the row compares equal when nothing else changed.
        if old.choices.iter().eq(row.choices.iter()) {
            row.choices = old.choices.clone();
        }
        if old != row {
            model.set_row_data(index, row);
        }
    }
    None
}

pub fn show_setup(window: &SetupWindow, model: &SetupModel) {
    window.set_font_family(crate::shell::font_family().into());
    window.set_state(
        match model.state {
            State::Ok => "ok",
            State::Failed => "failed",
            _ => "running",
        }
        .into(),
    );
    window.set_heading(model.heading().into());
    window.set_progress(model.value as f32);
    window.set_message(model.message.as_str().into());
    let steps: Vec<StepData> = STEPS
        .iter()
        .zip(&model.steps)
        .map(|(name, (step, note))| StepData { name: (*name).into(), state: step.name().into(), note: note.as_str().into() })
        .collect();
    window.set_steps(ModelRc::from(Rc::new(VecModel::from(steps))));
}
