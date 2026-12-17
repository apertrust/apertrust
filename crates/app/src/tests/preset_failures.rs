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

//! A tool preset's file that cannot be written, said where the person acted, through the
//! app's frame (decision 120): Save as Preset…'s dialog stays open with the reason under
//! its name, and Update's alert says why. The presets folder is blocked by a file where
//! its parent folder should be, so the write fails on every platform; the session is the
//! recorded one.

use apertrust_base::folders::{Folders, Given};
use apertrust_ui::alert;

use super::*;
use crate::presets::{Item, Presets};
use crate::testing::settings::Folder;

/// The tool whose presets the tests save.
const TOOL: &str = "exposure";

/// The app on Linux, whose host draws its alerts, with the photo open, Exposure's values
/// live, and the presets in `home`, `blocked` where a file takes the place of the folder
/// that holds them. Returns the folder of Exposure's presets.
fn bench_in_home(home: &Folder, blocked: bool) -> (Harness<'static, Bench>, PathBuf) {
    let given = Given {
        flag: "--user-data-dir",
        folder: home.0.clone(),
    };
    let folders = Folders::find(Some(given), None, false)
        .expect("usable")
        .expect("a folder");
    let folder = folders.presets(TOOL);
    let parent = home.0.join("presets");
    let _ = std::fs::remove_dir_all(&parent);
    if blocked {
        std::fs::write(&parent, "not a folder").expect("a file in the way");
    }
    let mut harness = helped_on(
        OperatingSystem::Nix,
        with_drawn_alerts(),
        settings::Help::default(),
    );
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let through = harness.state().record.count();
    harness
        .state()
        .queue(Event::Values(photo_values(1.2, through)));
    harness.run();
    harness.state_mut().app.shell.presets = Presets::new(Some(folders));
    harness.state_mut().forget_sent();
    (harness, folder)
}

/// The pull-down's `item` chosen for Exposure, the frames that carry it out run.
fn choose(harness: &mut Harness<'static, Bench>, item: Item) {
    let ctx = harness.ctx.clone();
    harness.state_mut().app.preset(TOOL, item, &ctx);
    harness.run();
}

/// The alerts asked so far.
fn alerts(harness: &Harness<'_, Bench>) -> Vec<alert::Request> {
    harness.state().host.0.borrow().alerts.clone()
}

/// Whether the host was asked to close the dialog open.
fn closing(harness: &Harness<'_, Bench>) -> bool {
    harness.state().host.0.borrow().closing
}

/// Save pressed in the dialog's window, and what the app does with it carried out, the
/// window drawn again with what the app handed it.
fn press_save(harness: &mut Harness<'static, Bench>, window: &mut Harness<'static>) {
    window.get_by_role_and_label(Role::Button, "Save").click();
    window.run();
    harness.run();
    window.run();
}

/// Save as Preset… writes the preset and closes its dialog; where the file cannot be written
/// the dialog stays open with the write's reason under its name, nothing is chosen for
/// Update, and once the folder can be written Save works from the same dialog.
#[test]
fn a_save_that_cannot_write_keeps_the_dialog_open_saying_why() {
    // Each case: whether the folder is blocked, and whether the dialog goes with a file
    // written.
    for (blocked, written) in [(false, true), (true, false)] {
        let home = Folder::new(&format!("preset-save-{blocked}"));
        let (mut harness, folder) = bench_in_home(&home, blocked);
        choose(&mut harness, Item::Save);
        let mut window = harness.state().host.draw(OperatingSystem::Nix);
        press_save(&mut harness, &mut window);
        let said = |window: &Harness<'static>| {
            window
                .query_by_label_contains("Can’t save the preset: ")
                .is_some()
        };
        let case = format!("blocked {blocked}");
        assert_eq!(
            folder.join("Exposure 1.appreset").exists(),
            written,
            "{case}"
        );
        assert_eq!(closing(&harness), written, "{case}");
        assert_eq!(said(&window), !written, "{case}");
        let chosen = harness
            .state()
            .shell
            .presets
            .menu(TOOL, true)
            .unwrap()
            .chosen;
        assert_eq!(chosen.is_some(), written, "{case}");
        if blocked {
            assert!(harness.state().host.0.borrow().shown.is_some(), "still up");
            std::fs::remove_file(home.0.join("presets")).expect("unblocked");
            press_save(&mut harness, &mut window);
            assert!(closing(&harness), "the retry closes it");
            assert!(
                folder.join("Exposure 1.appreset").exists(),
                "the retry writes"
            );
        }
        assert!(alerts(&harness).is_empty(), "{case}: no alert for Save");
    }
}

/// Update asks first; where the file cannot be written an alert says why, naming the preset
/// and the write's reason, with one button; where it can, nothing more is asked.
#[test]
fn an_update_that_cannot_write_says_why_in_an_alert() {
    for blocked in [false, true] {
        let home = Folder::new(&format!("preset-update-{blocked}"));
        let (mut harness, folder) = bench_in_home(&home, blocked);
        choose(&mut harness, Item::Update("Bright".to_owned()));
        assert_eq!(alerts(&harness).len(), 1, "the question");
        answer_alert(
            &harness.state().host.clone(),
            dialog_host::Answer::Pressed(0),
        );
        harness.run();
        let asked = alerts(&harness);
        assert_eq!(folder.join("Bright.appreset").exists(), !blocked);
        if !blocked {
            assert_eq!(asked.len(), 1, "written: nothing more asked");
            continue;
        }
        let [_, told] = &asked[..] else {
            panic!("the question, then why: {asked:?}");
        };
        assert_eq!(told.title, "Can’t update the preset “Bright”");
        let reason = told
            .message
            .strip_prefix("Apertrust can’t write its file: ");
        assert!(reason.is_some_and(|reason| !reason.is_empty()), "{told:?}");
        let buttons: Vec<_> = (told.buttons.iter())
            .map(|button| (button.label.as_str(), button.role))
            .collect();
        assert_eq!(buttons, [("OK", alert::Role::Cancel)]);
    }
}
