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

use apertrust_ui::Locale;

use super::*;
use crate::testing::settings::Folder;

const RADEON: &str = "AMD Radeon 780M Graphics";

fn tried(adapter: &str, backend: Backend) -> Tried {
    Tried::of(adapter.to_owned(), backend)
}

/// The marker at `path`, as this start's, with what it found.
fn mine(path: &std::path::Path) -> (Marker, Option<Tried>) {
    match Marker::open(path.to_owned()) {
        Opened::Mine(marker, found) => (marker, found),
        other => panic!("not this start's: {other:?}"),
    }
}

/// A marker written names what it tried; a start that ends without removing it, as a
/// crash does, leaves it for the next to find; one removed, or emptied, is none; one
/// that is not a marker is none, and replaced.
#[test]
fn a_marker_names_the_card_and_api_it_tried() {
    let folder = Folder::new("start-marker");
    let path = folder.0.join("starting.toml");
    let (mut marker, found) = mine(&path);
    assert_eq!(found, None);
    let radeon = tried(RADEON, Backend::Dx12);
    assert!(marker.write(&radeon));
    drop(marker);
    let text = std::fs::read_to_string(&path).expect("written");
    assert!(
        text.contains("adapter = \"AMD Radeon 780M Graphics\""),
        "{text}"
    );
    assert!(text.contains("backend = \"dx12\""), "{text}");
    let (marker, found) = mine(&path);
    assert_eq!(found, Some(radeon));
    marker.remove();
    assert!(!path.exists());
    assert_eq!(mine(&path).1, None);
    std::fs::write(&path, "not = [a marker").expect("written");
    assert_eq!(mine(&path).1, None);
    // `WGPU_BACKEND`'s text, where it chose the API, is named too.
    let mut variable = tried("", Backend::Auto);
    variable.variable = Some("gl".into());
    let (mut marker, _) = mine(&path);
    assert!(marker.write(&variable));
    drop(marker);
    assert_eq!(mine(&path).1, Some(variable));
    // So is a start on the API left after another did not start.
    let alternate = Tried {
        alternate: true,
        ..tried("", Backend::Dx12)
    };
    let (mut marker, _) = mine(&path);
    assert!(marker.write(&alternate));
    drop(marker);
    let text = std::fs::read_to_string(&path).expect("written");
    assert!(text.contains("alternate = true"), "{text}");
    assert_eq!(mine(&path).1, Some(alternate));
}

/// Two starts at once, as where neither could take the instance lock: the second finds
/// the marker locked by the first, under way, and neither reads it as a start that did
/// not finish nor writes its own; the first's lock goes with it, and only then is what
/// it left read.
#[test]
fn a_marker_another_start_holds_is_that_start_s_under_way() {
    let folder = Folder::new("start-marker-two");
    let path = folder.0.join("starting.toml");
    let (mut first, _) = mine(&path);
    assert!(first.write(&tried(RADEON, Backend::Dx12)));
    assert!(matches!(Marker::open(path.clone()), Opened::Busy));
    let graphics = || tried(RADEON, Backend::Dx12);
    let (run, second) = begin(Some(path.clone()), false, graphics());
    assert_eq!(run, Run::Settings);
    assert!(second.is_none());
    // The first draws its window and removes it: the next start finds nothing.
    first.remove();
    let (run, third) = begin(Some(path.clone()), false, graphics());
    assert_eq!(run, Run::Settings);
    assert!(third.is_some());
}

/// A user data folder that cannot be written has no marker, and nothing stops: the
/// start goes on as without one.
#[test]
fn a_folder_that_cannot_be_written_has_no_marker() {
    let folder = Folder::new("start-marker-read-only");
    // A file where the folder should be: nothing can be written in it, on every
    // platform, as in a read-only one.
    let blocked = folder.0.join("blocked");
    std::fs::write(&blocked, b"").expect("a file");
    let path = blocked.join("starting.toml");
    assert!(matches!(Marker::open(path.clone()), Opened::Nothing));
    let (run, marker) = begin(Some(path), false, Tried::automatic());
    assert_eq!(run, Run::Settings);
    assert!(marker.is_none());
    let mut pending = Pending::new(None);
    pending.frame(&egui::Context::default());
    pending.abandon();
    pending.finish();
}

/// `--safe-mode` first, saying nothing; else a marker found: Automatic in place of the
/// card and API it names, the CPU in place of Automatic, Automatic again where the
/// CPU did not open; else the settings decide.
#[test]
fn a_start_after_one_that_did_not_finish_takes_automatic_or_the_cpu() {
    // On Linux, whose Automatic loads Vulkan alone, nothing is left out.
    let linux = wgpu::Backends::VULKAN | wgpu::Backends::GL;
    let decide = |found, safe| decide_in(found, safe, linux);
    let radeon = tried(RADEON, Backend::Vulkan);
    let graphics = || tried(RADEON, Backend::Dx12);
    let run = decide(Some(radeon.clone()), false);
    assert_eq!(run, Run::Automatic(radeon.clone(), Backend::Auto));
    assert_eq!(run.instead(), Some(("", Backend::Auto, UNFINISHED)));
    assert_eq!(run.tries(graphics()), Tried::automatic());
    let automatic = Notice::Automatic(radeon.clone(), Backend::Auto);
    assert_eq!(run.notice(false), Some(automatic));
    let run = decide(Some(Tried::automatic()), false);
    assert_eq!(run, Run::Cpu(Backend::Auto));
    assert_eq!(run.instead(), Some((gpu::CPU, Backend::Auto, UNFINISHED)));
    assert_eq!(run.tries(graphics()), tried("cpu", Backend::Auto));
    assert_eq!(run.notice(true), Some(Notice::Cpu(Backend::Auto)));
    assert_eq!(run.notice(false), Some(Notice::AutomaticAgain));
    // The API alone, or the card alone, is not Automatic.
    let api = tried("", Backend::Vulkan);
    let run = decide(Some(api.clone()), false);
    assert_eq!(run, Run::Automatic(api, Backend::Auto));
    for found in [None, Some(radeon), Some(Tried::automatic())] {
        let safe = decide(found, true);
        assert_eq!(safe, Run::SafeMode);
        assert_eq!(safe.instead(), Some(("", Backend::Auto, "--safe-mode")));
        assert_eq!(safe.notice(false), None);
        assert_eq!(safe.tries(graphics()), Tried::automatic());
    }
    let settings = decide(None, false);
    assert_eq!((settings.instead(), settings.notice(false)), (None, None));
    assert_eq!(settings.tries(graphics()), tried(RADEON, Backend::Dx12));
}

/// On Windows, whose Automatic loads Direct3D 12 and Vulkan both, the API a start that
/// did not finish tried is left out, so a driver that crashes as it loads is not loaded
/// again: Vulkan's crash opens Automatic on Direct3D 12, and Direct3D 12's on Vulkan,
/// each said and each kept by Keep, and the API left not starting either opens the
/// CPU; Automatic's opens the CPU on Direct3D 12 alone, WARP's, Vulkan left out, kept
/// so. A card alone, or `WGPU_BACKEND`'s API, leaves no
/// API out.
#[test]
fn on_windows_the_api_that_did_not_start_is_left_out() {
    use apertrust_engine::settings::registry::{ENGINE_ADAPTER, ENGINE_BACKEND};
    let windows = wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::GL;
    let decide = |found| decide_in(Some(found), false, windows);
    let words = Translator::new(Locale::EnGb);
    let os = OperatingSystem::Windows;
    let vulkan = tried("", Backend::Vulkan);
    let run = decide(vulkan.clone());
    assert_eq!(run, Run::Automatic(vulkan.clone(), Backend::Dx12));
    assert_eq!(run.instead(), Some(("", Backend::Dx12, UNFINISHED)));
    let graphics = tried(RADEON, Backend::Vulkan);
    let alternate = Tried {
        alternate: true,
        ..tried("", Backend::Dx12)
    };
    assert_eq!(run.tries(graphics.clone()), alternate);
    // That start not finishing either: the CPU, never Vulkan again.
    assert_eq!(decide(alternate), Run::Cpu(Backend::Dx12));
    let notice = run.notice(false).expect("a notice");
    assert_eq!(
        notice.words(&words, os),
        "Apertrust did not start last time on Vulkan, so it started with Automatic on \
         Direct3D 12"
    );
    let keep: Vec<String> = notice
        .buttons(&words, os)
        .into_iter()
        .map(|b| b.0)
        .collect();
    assert_eq!(keep, ["Keep Automatic on Direct3D 12", "Try again"]);
    let dx12 = Change::Set(ENGINE_BACKEND.id, "dx12".into());
    assert_eq!(
        notice.kept(),
        [Change::Reset(ENGINE_ADAPTER.id), dx12.clone()]
    );
    // The card and Direct3D 12: Vulkan.
    let radeon = tried(RADEON, Backend::Dx12);
    let notice = decide(radeon.clone()).notice(false).expect("a notice");
    assert_eq!(notice, Notice::Automatic(radeon, Backend::Vulkan));
    assert_eq!(
        notice.words(&words, os),
        "Apertrust did not start last time with AMD Radeon 780M Graphics on Direct3D 12, \
         so it started with Automatic on Vulkan"
    );
    let vulkan = Change::Set(ENGINE_BACKEND.id, "vulkan".into());
    assert_eq!(notice.kept(), [Change::Reset(ENGINE_ADAPTER.id), vulkan]);
    // Automatic: the CPU on Direct3D 12.
    let run = decide(Tried::automatic());
    assert_eq!(run, Run::Cpu(Backend::Dx12));
    assert_eq!(run.tries(graphics), tried("cpu", Backend::Dx12));
    let notice = run.notice(true).expect("a notice");
    let cpu = Change::Set(ENGINE_ADAPTER.id, "cpu".into());
    assert_eq!(notice.kept(), [cpu, dx12]);
    // A card on Automatic's APIs leaves both in; so does an API `WGPU_BACKEND` chose.
    let card = tried(RADEON, Backend::Auto);
    assert_eq!(decide(card.clone()), Run::Automatic(card, Backend::Auto));
    let variable = Tried {
        variable: Some("vulkan".into()),
        ..tried("", Backend::Vulkan)
    };
    let run = decide(variable.clone());
    assert_eq!(run, Run::Automatic(variable, Backend::Auto));
    let notice = run.notice(false).expect("a notice");
    let reset = [
        Change::Reset(ENGINE_ADAPTER.id),
        Change::Reset(ENGINE_BACKEND.id),
    ];
    assert_eq!(notice.kept(), reset);
}

/// Start after start, as `main` begins each before the device opens: the settings'
/// card written; that start not finishing, Automatic and its own marker; that not
/// finishing either, the CPU; a start whose window drew leaves none, and the settings
/// decide again.
#[test]
fn each_start_writes_what_it_tries_before_the_device_and_the_next_reads_it() {
    let folder = Folder::new("start-marker-starts");
    let path = folder.0.join("starting.toml");
    let graphics = || tried(RADEON, Backend::Auto);
    let begin = |safe| begin(Some(path.clone()), safe, graphics());
    let (run, written) = begin(false);
    assert_eq!(run, Run::Settings);
    // It crashed: no frame drawn, the marker left, its lock gone with it.
    drop(written);
    let (run, written) = begin(false);
    assert_eq!(run, Run::Automatic(graphics(), Backend::Auto));
    drop(written);
    let (run, written) = begin(false);
    assert_eq!(run, Run::Cpu(Backend::software()));
    // That one drew its window.
    written.expect("written").remove();
    let (run, written) = begin(true);
    assert_eq!(run, Run::SafeMode);
    drop(written);
    // `--safe-mode` again over a marker left: no notice, and its own marker.
    let (run, _) = begin(true);
    assert_eq!(run, Run::SafeMode);
    // No user data folder: no marker, the settings decide.
    let (run, marker) = super::begin(None, false, graphics());
    assert_eq!((run, marker.is_none()), (Run::Settings, true));
}

/// The notice names the card and the API, CPU for `cpu`, and leaves out the one that
/// was Automatic; Keep sets the settings to what runs.
#[test]
fn the_notice_says_what_did_not_start_and_keep_sets_what_runs() {
    use apertrust_engine::settings::registry::{ENGINE_ADAPTER, ENGINE_BACKEND};
    let words = Translator::new(Locale::EnGb);
    let os = OperatingSystem::Windows;
    let said = |tried: Tried| Notice::Automatic(tried, Backend::Auto).words(&words, os);
    assert_eq!(
        said(tried(RADEON, Backend::Dx12)),
        "Apertrust did not start last time with AMD Radeon 780M Graphics on Direct3D 12, \
         so it started with Automatic"
    );
    assert_eq!(
        said(tried(RADEON, Backend::Auto)),
        "Apertrust did not start last time with AMD Radeon 780M Graphics, so it started \
         with Automatic"
    );
    assert_eq!(
        said(tried("cpu", Backend::Vulkan)),
        "Apertrust did not start last time with CPU on Vulkan, so it started with \
         Automatic"
    );
    assert_eq!(
        said(tried("", Backend::Vulkan)),
        "Apertrust did not start last time on Vulkan, so it started with Automatic"
    );
    assert_eq!(
        Notice::Cpu(Backend::Auto).words(&words, os),
        "Apertrust did not start last time with Automatic, so it started on the CPU, \
         which is slower"
    );
    assert_eq!(
        Notice::AutomaticAgain.words(&words, os),
        "Apertrust did not start last time with Automatic, and this graphics API has no \
         CPU adapter, so it started with Automatic again"
    );
    let reset = [
        Change::Reset(ENGINE_ADAPTER.id),
        Change::Reset(ENGINE_BACKEND.id),
    ];
    assert_eq!(
        Notice::Automatic(tried(RADEON, Backend::Dx12), Backend::Auto).kept(),
        reset
    );
    let cpu = Change::Set(ENGINE_ADAPTER.id, "cpu".into());
    let kept = Notice::Cpu(Backend::Auto).kept();
    assert_eq!(kept, [cpu, Change::Reset(ENGINE_BACKEND.id)]);
    // In every language.
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let words = Translator::new(locale);
        for id in [
            "start-failed",
            "start-failed-card",
            "start-failed-api",
            "start-failed-on",
            "start-failed-api-on",
            "start-failed-keep-automatic-on",
            "start-failed-automatic",
            "start-failed-automatic-again",
            "start-failed-keep-automatic",
            "start-failed-keep-cpu",
            "start-failed-retry",
            "start-failed-close",
            "start-failed-overridden",
        ] {
            assert!(words.has(id), "{locale:?}: {id}");
        }
    }
}

/// The notice in a window, as the app draws it, and what was pressed in it.
fn notice_in(notice: Notice) -> egui_kittest::Harness<'static, (Notice, Vec<Pressed>)> {
    notice_held(notice, false)
}

/// The same, after a Keep that `--conf` `held`, or not.
fn notice_held(
    notice: Notice,
    held: bool,
) -> egui_kittest::Harness<'static, (Notice, Vec<Pressed>)> {
    egui_kittest::Harness::builder()
        .with_size(egui::vec2(820.0, 240.0))
        .with_os(OperatingSystem::Windows)
        .with_context_setup(|ctx| {
            let dark = apertrust_ui::Theme::builtin(apertrust_ui::Builtin::Dark);
            apertrust_ui::install(ctx, dark);
            apertrust_ui::set_locale(ctx, Locale::EnGb);
        })
        .build_ui_state(
            move |ui, (notice, pressed): &mut (Notice, Vec<Pressed>)| {
                // Over the photo's surround, as over the main window.
                let t = theme(ui.ctx());
                let all = ui.ctx().content_rect();
                ui.painter().rect_filled(all, 0.0, t.colors.photo_surround);
                pressed.extend(notice.show(ui.ctx(), 40.0, held));
            },
            (notice, Vec::new()),
        )
}

/// Screen readers hear the words once, as they appear (a polite live region), then
/// Keep and Try again, each a button that says what it does; where the CPU did not
/// open, Close alone, and no Keep CPU.
#[test]
fn the_notice_is_read_then_its_buttons() {
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let mut harness = notice_in(Notice::Automatic(
        tried(RADEON, Backend::Dx12),
        Backend::Auto,
    ));
    harness.run();
    let said = "Apertrust did not start last time with AMD Radeon 780M Graphics on \
                Direct3D 12, so it started with Automatic";
    let label = harness.get_by_role_and_label(egui::Role::Label, said);
    let polite = egui::accesskit::Live::Polite;
    assert_eq!(label.accesskit_node().data().live(), Some(polite));
    harness
        .get_by_role_and_label(egui::Role::Button, "Keep Automatic")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(egui::Role::Button, "Try again")
        .click();
    harness.run();
    assert_eq!(harness.state().1, [Pressed::Keep, Pressed::Retry]);
    let harness = notice_in(Notice::Cpu(Backend::Auto));
    harness.get_by_role_and_label(egui::Role::Button, "Keep CPU");
    let mut harness = notice_in(Notice::AutomaticAgain);
    harness.run();
    assert!(harness.query_by_label("Keep CPU").is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, "Close")
        .click();
    harness.run();
    assert_eq!(harness.state().1, [Pressed::Close]);
}

/// Keep changes nothing while `--conf` sets the card or the API for the run, as the
/// store refuses it: the notice then stays, saying why under its words, in a polite
/// live region, its buttons as they were.
#[test]
fn keep_is_held_while_conf_sets_the_card_or_the_api() {
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let conf = |given: &[&str]| {
        let given: Vec<String> = given.iter().map(|&text| text.to_owned()).collect();
        let overrides = crate::settings::overrides(&given).expect("read");
        Keeper::open_in(None, &overrides).0
    };
    assert!(!held(&conf(&[])));
    assert!(!held(&conf(&["scale=1.5"])));
    assert!(held(&conf(&["engine.adapter=missing"])));
    assert!(held(&conf(&["engine.backend=vulkan"])));
    let mut harness = notice_held(
        Notice::Automatic(tried(RADEON, Backend::Dx12), Backend::Auto),
        true,
    );
    harness.run();
    let why = "--conf sets the graphics card or API for this run, so nothing was kept. \
               Start Apertrust without it to keep this.";
    let label = harness.get_by_role_and_label(egui::Role::Label, why);
    let polite = egui::accesskit::Live::Polite;
    assert_eq!(label.accesskit_node().data().live(), Some(polite));
    harness.get_by_role_and_label(egui::Role::Button, "Keep Automatic");
    harness.get_by_role_and_label(egui::Role::Button, "Try again");
    let harness = notice_in(Notice::Cpu(Backend::Auto));
    assert!(harness.query_by_label_contains("--conf").is_none());
}

/// Over the window's top, under its 40-point strip.
#[test]
fn the_notice_in_the_dark_theme() {
    let mut harness = notice_in(Notice::Automatic(
        tried(RADEON, Backend::Dx12),
        Backend::Auto,
    ));
    harness.run();
    harness.snapshot("start-failed-notice-dark");
}

/// The marker is removed once a frame has been drawn into the window, not before: not
/// after frames the renderer skipped, as it does where the window's surface was lost,
/// each asking for another; the removal is waited for as the app ends.
#[test]
fn the_marker_goes_once_a_frame_is_drawn() {
    let folder = Folder::new("start-marker-frame");
    let path = folder.0.join("starting.toml");
    let (mut marker, _) = mine(&path);
    assert!(marker.write(&tried(RADEON, Backend::Dx12)));
    // `frame` as `logic` calls it before each frame, then `mark` in its drawing.
    let mut harness = egui_kittest::Harness::builder().wgpu().build_ui_state(
        |ui, pending: &mut Pending| {
            pending.frame(ui.ctx());
            pending.mark(ui.ctx());
        },
        Pending::new(Some(marker)),
    );
    // Frames run, none drawn: as many as egui counts, the renderer skipping each.
    for _ in 0..3 {
        harness.step();
        assert!(harness.state().waiting(), "not before a frame is drawn");
        assert!(harness.ctx.has_requested_repaint());
    }
    assert!(matches!(Marker::open(path.clone()), Opened::Busy));
    harness.render().expect("drawn");
    assert!(harness.state().waiting(), "not until the next frame");
    // A quit may arrive before another frame observes the successful drawing.
    harness.state_mut().finish();
    assert!(!harness.state().waiting());
    assert!(!path.exists());
}

/// At the smallest interface size on a screen X11 scales below 1, under half a physical
/// pixel a point, the callback still covers a pixel, so the renderer runs it.
#[test]
fn the_marker_goes_at_the_smallest_scale() {
    let folder = Folder::new("start-marker-small");
    let path = folder.0.join("starting.toml");
    let (mut marker, _) = mine(&path);
    assert!(marker.write(&tried(RADEON, Backend::Dx12)));
    let mut harness = egui_kittest::Harness::builder()
        .wgpu()
        .with_pixels_per_point(0.5 * 0.75)
        .build_ui_state(
            |ui, pending: &mut Pending| {
                pending.frame(ui.ctx());
                pending.mark(ui.ctx());
            },
            Pending::new(Some(marker)),
        );
    harness.render().expect("drawn");
    harness.step();
    harness.state_mut().finish();
    assert!(!harness.state().waiting(), "a frame was drawn");
    assert!(!path.exists());
}
