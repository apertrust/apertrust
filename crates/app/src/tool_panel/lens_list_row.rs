// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! Lens list rows (`docs/gui.md`, Lens list rows; [`apertrust_tools::Row::LensList`]): a
//! text control whose names the session lists on request, Lens correction's Camera model and
//! Lens model. The row asks for the names as its list opens (`Command::TextChoices`), keeps
//! the answer to its latest request ([`Names`]) and gives it to the open list, and a choice
//! is a control's change as any other, whose follow writes the session adds in the same
//! step.

use apertrust_engine::session::ToolState;
use apertrust_plugin::{TextChoice, TextChoices, Unavailable};
use apertrust_tools::{ProcessingDefinition, messages};
use apertrust_ui::Translator;
use apertrust_ui::components::{Candidate, LensList, LensListAction, Lists};
use eframe::egui;

use crate::mirror::pending::control;

use super::processing::words_of;
use super::{Change, Panels, mark};

/// The lists the latest lens list row to open asked the session for, and its answer. One at
/// a time: a list is open alone, and opening another asks again.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    asked: Option<Asked>,
}

#[derive(Debug, Clone, PartialEq)]
struct Asked {
    tool: &'static str,
    control: &'static str,
    /// The number of the command that asked: an answer to an earlier one is not kept.
    command: u64,
    /// The answer, none until it comes.
    lists: Option<Lists>,
}

impl Names {
    /// The row of `control` of `tool` asked as the command numbered `command`; what it held
    /// of an earlier request is forgotten, so the list opens with its notice.
    pub fn asked(&mut self, tool: &'static str, control: &'static str, command: u64) {
        self.asked = Some(Asked {
            tool,
            control,
            command,
            lists: None,
        });
    }

    /// Keeps the session's answer to the command numbered `command` where it answers the
    /// latest request. A list the operation cannot give is kept empty.
    pub fn receive(&mut self, command: u64, choices: &Result<TextChoices, Unavailable>) {
        if let Some(asked) = self.asked.as_mut().filter(|asked| asked.command == command) {
            asked.lists = Some(match choices {
                Ok(choices) => lists(choices),
                Err(_) => Lists::default(),
            });
        }
    }

    /// The answer held for `control` of `tool`, where it is the latest request's.
    pub fn lists(&self, tool: &str, control: &str) -> Option<&Lists> {
        (self.asked.as_ref())
            .filter(|asked| asked.tool == tool && asked.control == control)
            .and_then(|asked| asked.lists.as_ref())
    }

    /// Forgets the request and its answer, which are the photo's: as another photo opens.
    pub fn forget(&mut self) {
        self.asked = None;
    }
}

/// The session's choices as the row lists them.
fn lists(choices: &TextChoices) -> Lists {
    let candidate = |choice: &TextChoice| Candidate {
        value: choice.value.clone(),
        maker: choice.group.clone(),
        label: choice.label.clone(),
    };
    Lists {
        matches: choices.matches.iter().map(candidate).collect(),
        all: choices.all.iter().map(candidate).collect(),
    }
}

/// The tool's lens list row for `id`: its name, a hollow marker while the operation's note
/// `not_found` or `not_detected` is on, and its list, asked for as it opens.
#[expect(
    clippy::too_many_arguments,
    reason = "the row's words, its state and what it declares, as the other rows' functions take them"
)]
pub(super) fn lens_list_row(
    ui: &mut egui::Ui,
    words: &Translator,
    definition: &ProcessingDefinition,
    id: &'static str,
    [not_found, not_detected]: [&'static str; 2],
    state: &ToolState,
    panels: &Panels,
    changes: &mut Vec<Change>,
) {
    let tool = definition.tool.id;
    let Some(shown) = control(state, id) else {
        return;
    };
    let apertrust_engine::session::ControlValue::Text(held) = &shown.value else {
        return;
    };
    let [label, full, promise] = words_of(words, tool, id, None);
    // The note that says why the name is not the database's, the first of the two.
    let [found, detected] = messages::lens_list(tool, id);
    let on = |note: &str| state.notes.iter().any(|on| on.id == note);
    let why = [(not_found, found), (not_detected, detected)]
        .into_iter()
        .find(|(note, _)| on(note))
        .map(|(_, words_id)| words.text(&words_id));
    let mut row = LensList::new(&label, &full, held)
        .promise(&promise)
        .mark(mark(shown.mark))
        .enabled(shown.available)
        .lists(panels.names.lists(tool, id));
    if let Some(why) = &why {
        row = row.unmatched(why);
    }
    match row.show(ui) {
        Some(LensListAction::Open) => changes.push(Change::AskNames { tool, control: id }),
        Some(LensListAction::Pick(name)) => changes.push(Change::Set {
            tool,
            control: id,
            value: apertrust_engine::session::ControlValue::Text(name),
            done: true,
        }),
        Some(LensListAction::ToggleKeep) => changes.push(Change::Keep {
            tool,
            control: id,
            kept: shown.mark != Some(apertrust_engine::session::Mark::Kept),
        }),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(group: &str, label: &str) -> TextChoice {
        TextChoice {
            value: label.to_owned(),
            group: group.to_owned(),
            label: label.to_owned(),
            details: Vec::new(),
        }
    }

    /// An answer is kept only for the command that was asked last and the row that asked,
    /// and forgotten as the next request or the next photo replaces it.
    #[test]
    fn an_answer_is_kept_for_the_latest_request_alone() {
        let answer = Ok(TextChoices {
            matches: vec![choice("Fujifilm", "X-T3")],
            all: vec![choice("Canon", "EOS R"), choice("Fujifilm", "X-T3")],
        });
        let mut names = Names::default();
        names.asked("lens_correction", "camera_model", 4);
        // An answer to an earlier command, or before any, is not kept.
        names.receive(3, &answer);
        assert_eq!(names.lists("lens_correction", "camera_model"), None);
        names.receive(4, &answer);
        let held = names.lists("lens_correction", "camera_model").unwrap();
        assert_eq!(held.matches.len(), 1);
        assert_eq!(held.matches[0].maker, "Fujifilm");
        assert_eq!(held.all.len(), 2);
        // It is the asking row's: another row's has none.
        assert_eq!(names.lists("lens_correction", "lens_model"), None);
        // Asking again, for the same row or another, forgets it until the new answer.
        names.asked("lens_correction", "lens_model", 5);
        assert_eq!(names.lists("lens_correction", "camera_model"), None);
        assert_eq!(names.lists("lens_correction", "lens_model"), None);
        names.receive(5, &answer);
        assert!(names.lists("lens_correction", "lens_model").is_some());
        names.forget();
        assert_eq!(names.lists("lens_correction", "lens_model"), None);
    }

    /// A list the operation cannot give is kept empty, so the open list stops reading.
    #[test]
    fn a_list_that_is_unavailable_is_kept_empty() {
        let mut names = Names::default();
        names.asked("lens_correction", "lens_model", 2);
        let why = Unavailable {
            operation: "lens",
            what: "text_choices",
            why: "no database".to_owned(),
        };
        names.receive(2, &Err(why));
        assert_eq!(
            names.lists("lens_correction", "lens_model"),
            Some(&Lists::default())
        );
    }
}
