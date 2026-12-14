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

use super::*;
use crate::settings::{self, Keeper};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

#[test]
fn an_alert_s_answer_is_the_button_and_whether_the_box_was_ticked() {
    assert_eq!(Answer::of(Some(0), false), Answer::Pressed(0));
    assert_eq!(Answer::of(Some(0), true), Answer::Ticked(0));
    assert_eq!(Answer::of(Some(1), true), Answer::Ticked(1));
    // Taken away, there is no answer to tick.
    assert_eq!(Answer::of(None, true), Answer::Dismissed);
    assert!(Answer::Ticked(0).confirmed() && Answer::Ticked(0).ticked());
    assert!(Answer::Pressed(0).confirmed() && !Answer::Pressed(0).ticked());
    assert!(!Answer::Ticked(1).confirmed() && Answer::Ticked(1).ticked());
    assert!(!Answer::Dismissed.confirmed() && !Answer::Dismissed.ticked());
}

#[test]
fn a_drawn_alert_taken_away_answers_dismissed_and_wakes_the_app() {
    let answer = Rc::new(Cell::new(None));
    let request = alert::Request::new("Title", "Message").button("OK", alert::Role::Default);
    let wake = egui::Context::default();
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let called = Arc::clone(&calls);
    wake.set_request_repaint_callback(move |_| {
        called.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });
    let dialog = alert_dialog::AlertDialog::new(&request, Rc::clone(&answer), &wake);
    assert_eq!(dialog.form(OperatingSystem::Nix), Form::Modal);
    drop(dialog);
    assert_eq!(answer.get(), Some(Answer::Dismissed));
    assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 1);
}

#[test]
fn a_drawn_alert_s_window_is_one_alert_dialog_named_once_by_its_title() {
    let answer = Rc::new(Cell::new(None));
    let request = alert::Request::new("Overwrite?", "The old files go.")
        .button("Overwrite", alert::Role::Destructive)
        .button("Cancel", alert::Role::Cancel);
    let wake = egui::Context::default();
    let dialog = alert_dialog::AlertDialog::new(&request, Rc::clone(&answer), &wake);
    let mut harness = harness()
        .with_size(egui::vec2(480.0, 240.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, dialog: &mut alert_dialog::AlertDialog| {
                draw(ui, dialog);
            },
            dialog,
        );
    harness.run();
    let alerts: Vec<String> = harness
        .query_all_by_role(Role::AlertDialog)
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(alerts, ["Overwrite?"]);
    assert_eq!(harness.query_all_by_role(Role::Dialog).count(), 0);
}

/// A dialog's context on `os`, shadowed as the host makes it for a main window on
/// Wayland or not (`wayland`).
fn hosted(os: OperatingSystem, wayland: bool) -> egui::Context {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    ctx.set_os(os);
    set_shadow(&ctx, platform::shadowed(os, wayland));
    ctx
}

#[test]
fn a_window_s_content_s_least_and_kept_sizes_leave_out_its_frame_and_margins() {
    let on = |os, wayland| hosted(os, wayland);
    assert_eq!(chrome(&on(OperatingSystem::Mac, false)), egui::Vec2::ZERO);
    // Windows: the strip above alone.
    assert_eq!(
        chrome(&on(OperatingSystem::Windows, false)),
        egui::vec2(0.0, FRAME)
    );
    // X11: the strip above alone.
    let x11 = chrome(&on(OperatingSystem::Nix, false));
    assert_eq!(x11, egui::vec2(0.0, FRAME));
    // Wayland: the strip, and the shadow's margin and the border on each side.
    let side = 2.0 * (MARGIN + Theme::default().shape.hairline);
    let wayland = chrome(&on(OperatingSystem::Nix, true));
    assert_eq!(wayland, egui::vec2(side, FRAME + side));
    // As `draw` measures it: the content's size and this room are the window's.
    #[derive(Debug)]
    struct Fixed;
    impl Dialog for Fixed {
        fn id(&self) -> &'static str {
            "fixed"
        }
        fn title(&self, _: &egui::Context) -> String {
            "Fixed".to_owned()
        }
        fn form(&self, _: OperatingSystem) -> Form {
            Form::Modeless
        }
        fn look(&self, t: &apertrust_ui::Theme) -> Look {
            Look {
                background: t.colors.panel,
                margin: 0.0,
            }
        }
        fn keys(&self, _: OperatingSystem) -> Keys {
            Keys::default()
        }
        fn show(&mut self, ui: &mut egui::Ui) -> Asks {
            ui.allocate_exact_size(egui::vec2(300.0, 200.0), egui::Sense::hover());
            Asks::default()
        }
    }
    for (os, wayland) in [
        (OperatingSystem::Mac, false),
        (OperatingSystem::Windows, false),
        (OperatingSystem::Nix, false),
        (OperatingSystem::Nix, true),
    ] {
        let mut harness = harness()
            .with_size(egui::vec2(600.0, 400.0))
            .with_os(os)
            .with_context_setup(move |ctx| {
                apertrust_ui::install(ctx, Theme::default());
                set_shadow(ctx, platform::shadowed(os, wayland));
            })
            .build_ui_state(
                |ui, sizes: &mut Vec<egui::Vec2>| sizes.push(draw(ui, &mut Fixed).size),
                Vec::new(),
            );
        harness.run();
        let size = *harness.state().last().expect("drawn");
        let chrome = chrome(&harness.ctx);
        assert_eq!(size, egui::vec2(300.0, 200.0) + chrome, "{os:?} {wayland}");
    }
}

#[test]
fn a_resizable_window_resizes_from_its_edge_to_just_inside_its_card() {
    use egui::ResizeDirection as Way;
    let on = |os, wayland| hosted(os, wayland);
    // Where no card is inset, X11's among them, the main window's band.
    for (os, wayland) in [
        (OperatingSystem::Mac, false),
        (OperatingSystem::Windows, false),
        (OperatingSystem::Nix, false),
    ] {
        assert_eq!(
            resize_band(&on(os, wayland)),
            crate::window::RESIZE_BAND,
            "{os:?}"
        );
    }
    let linux = on(OperatingSystem::Nix, true);
    let card = card_inset(&linux);
    assert_eq!(card, MARGIN + Theme::default().shape.hairline);
    let band = resize_band(&linux);
    assert_eq!(band, card + crate::window::RESIZE_BAND);
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0));
    let at = |x, y| crate::window::resize_direction(window, egui::pos2(x, y), band);
    // The transparent margin, the card's border and just inside it resize.
    assert_eq!(at(1.0, 200.0), Some(Way::West));
    assert_eq!(at(card + 2.0, 200.0), Some(Way::West));
    assert_eq!(at(300.0, 400.0 - card - 2.0), Some(Way::South));
    assert_eq!(at(card + 2.0, card + 2.0), Some(Way::NorthWest));
    // Further in is the content's.
    assert_eq!(at(band + 1.0, 200.0), None);
}

#[test]
fn a_drawn_alert_whose_window_failed_answers_failed_whenever_its_dialog_drops() {
    let request = alert::Request::new("Title", "Message").button("OK", alert::Role::Default);
    let wake = egui::Context::default();
    // Dropped first, as `make_window` drops it, then set by `make`.
    let answer = Rc::new(Cell::new(None));
    drop(alert_dialog::AlertDialog::new(
        &request,
        Rc::clone(&answer),
        &wake,
    ));
    answer.set(Some(Answer::Failed));
    assert_eq!(answer.get(), Some(Answer::Failed));
    // Set first: the drop leaves it.
    let answer = Rc::new(Cell::new(None));
    let dialog = alert_dialog::AlertDialog::new(&request, Rc::clone(&answer), &wake);
    answer.set(Some(Answer::Failed));
    drop(dialog);
    assert_eq!(answer.get(), Some(Answer::Failed));
}

#[test]
fn a_drawn_alert_is_asked_once_and_a_second_ask_meanwhile_is_busy() {
    let answer = Rc::new(Cell::new(None));
    let request = alert::Request::new("Title", "Message").button("OK", alert::Role::Default);
    let main = egui::Context::default();
    let mut asked = None;
    assert_eq!(
        ask_drawn(&mut asked, false, &request, &answer, &main),
        Ask::Shown
    );
    let dialog = &asked.as_ref().expect("asked").dialog;
    assert_eq!(dialog.id(), "alert");
    assert_eq!(dialog.form(OperatingSystem::Nix), Form::Modal);
    // Asked, then open: a second ask asks nothing, and the first is left to answer.
    assert_eq!(
        ask_drawn(&mut asked, false, &request, &answer, &main),
        Ask::Busy
    );
    let mut none = None;
    assert_eq!(
        ask_drawn(&mut none, true, &request, &answer, &main),
        Ask::Busy
    );
    assert!(none.is_none());
    assert_eq!(answer.get(), None);
    // Taken away before it was made, it answers dismissed.
    drop(asked);
    assert_eq!(answer.get(), Some(Answer::Dismissed));
}

#[test]
fn the_window_an_alert_rose_from_is_drawn_but_takes_no_input_and_a_press_raises_it() {
    use egui_winit::winit::dpi::PhysicalPosition;
    use egui_winit::winit::event::{DeviceId, ElementState, MouseButton};
    let device_id = DeviceId::dummy();
    let under = |handled, raises| UnderAlert { handled, raises };
    // Drawn, sized and focused as usual; its taking the focus raises the alert.
    for event in [
        WindowEvent::RedrawRequested,
        WindowEvent::Resized(PhysicalSize::new(640, 480)),
        WindowEvent::Moved(PhysicalPosition::new(10, 10)),
        WindowEvent::Focused(false),
        WindowEvent::CursorLeft { device_id },
    ] {
        assert_eq!(under_alert(&event), under(true, false), "{event:?}");
    }
    assert_eq!(under_alert(&WindowEvent::Focused(true)), under(true, true));
    // A press, or its close, raises the alert and does nothing else.
    let press = |state| WindowEvent::MouseInput {
        device_id,
        state,
        button: MouseButton::Left,
    };
    for event in [press(ElementState::Pressed), WindowEvent::CloseRequested] {
        assert_eq!(under_alert(&event), under(false, true), "{event:?}");
    }
    // The rest of its input goes nowhere.
    for event in [
        press(ElementState::Released),
        WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(20.0, 20.0),
        },
        WindowEvent::CursorEntered { device_id },
        WindowEvent::Ime(egui_winit::winit::event::Ime::Commit("é".into())),
        WindowEvent::DroppedFile("photo.raw".into()),
    ] {
        assert_eq!(under_alert(&event), under(false, false), "{event:?}");
    }
}

#[test]
fn a_dialog_s_buttons_sit_at_its_end_in_the_order_given_for_readers_and_tab() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 80.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, clicked: &mut Vec<usize>| {
                clicked.extend(buttons(ui, &["Cancel", "OK"]));
            },
            Vec::new(),
        );
    harness.run();
    // In the tree as they are seen: Cancel, then the default button last, as the Mac
    // has them, both at the row's end.
    let names: Vec<String> = harness
        .get_all_by_role(Role::Button)
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(names, ["Cancel", "OK"]);
    let cancel = harness.get_by_label("Cancel").rect();
    let ok = harness.get_by_label("OK").rect();
    assert!(cancel.right() < ok.left(), "{cancel:?} {ok:?}");
    assert!(ok.right() > 390.0, "at the row's end: {ok:?}");
    // Tab meets them in the same order.
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(harness.get_by_label("Cancel").is_focused());
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(harness.get_by_label("OK").is_focused());
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(harness.state(), &[1]);
}

/// Settings as the host draws it in its window, what each frame asked kept.
struct Bench {
    content: settings_dialog::Settings,
    asked: Vec<Drawn>,
}

impl Bench {
    fn outputs(&self) -> Vec<Output> {
        self.asked.iter().flat_map(|d| d.outputs.clone()).collect()
    }

    fn closed(&self) -> bool {
        self.asked.iter().any(|d| d.close)
    }
}

/// Settings in its window on the Mac, as the shell opens it there.
fn settings_window() -> Harness<'static, Bench> {
    settings_on(OperatingSystem::Mac, &[])
}

/// Settings in its window on `os`, with `conf`'s `--conf` for the run, as the shell
/// opens it there: with a Close button but on the Mac.
fn settings_on(os: OperatingSystem, conf: &[&str]) -> Harness<'static, Bench> {
    let conf: Vec<String> = conf.iter().map(|c| (*c).to_owned()).collect();
    let overrides = settings::overrides(&conf).expect("read");
    let (keeper, _) = Keeper::open_in(None, &overrides);
    let settings = settings_dialog::Settings::new(&keeper, os != OperatingSystem::Mac);
    let mut harness = harness()
        .with_size(egui::vec2(1000.0, 760.0))
        .with_os(os)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, bench: &mut Bench| {
                // A frame's passes gathered as the host gathers them.
                let pass = draw(ui, &mut bench.content);
                let earlier = if ui.ctx().current_pass_index() == 0 {
                    None
                } else {
                    bench.asked.pop()
                };
                bench.asked.push(gathered(earlier, pass));
            },
            Bench {
                content: settings,
                asked: Vec::new(),
            },
        );
    harness.run();
    harness
}

#[test]
fn the_host_draws_a_close_and_a_strip_to_move_by_on_windows_and_linux() {
    for os in [
        OperatingSystem::Mac,
        OperatingSystem::Windows,
        OperatingSystem::Nix,
    ] {
        let mut harness = settings_on(os, &[]);
        let closes = harness
            .query_all_by_role_and_label(Role::Button, "Close")
            .count();
        // Settings' own Close on Windows and Linux, and the frame's after it.
        let expected = if os == OperatingSystem::Mac { 0 } else { 2 };
        assert_eq!(closes, expected, "{os:?}");
        if os == OperatingSystem::Mac {
            continue;
        }
        // The frame's close closes it as its Cancel.
        harness
            .query_all_by_role_and_label(Role::Button, "Close")
            .last()
            .expect("the frame's close")
            .click();
        harness.run();
        assert!(harness.state().closed());
        // A drag on the strip's empty part asks for a move, a right-click for the menu.
        let mut harness = settings_on(os, &[]);
        let close = harness
            .query_all_by_role_and_label(Role::Button, "Close")
            .last()
            .expect("the frame's close")
            .rect();
        // Where Find a setting is not, at the strip's start.
        let at = egui::pos2(strip(&harness).0.left() + 24.0, close.center().y);
        harness.drag_at(at);
        harness.hover_at(at + egui::vec2(30.0, 0.0));
        harness.run();
        harness.drop_at(at + egui::vec2(30.0, 0.0));
        harness.run();
        assert!(
            harness
                .state()
                .asked
                .iter()
                .any(|d| d.gesture == Some(Gesture::Move)),
            "moved"
        );
        harness.state_mut().asked.clear();
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
        assert!(
            harness
                .state()
                .asked
                .iter()
                .any(|d| matches!(d.gesture, Some(Gesture::Menu(_)))),
            "menu"
        );
    }
}

/// The strip at the top of the window drawn in `harness`, from the window's start to
/// its end, as far past its close, the last button so named, as the caption style
/// keeps it, and the texts its last frame painted in it.
fn strip<T>(harness: &Harness<'_, T>) -> (egui::Rect, Vec<(String, egui::Rect)>) {
    let close = harness
        .query_all_by_role_and_label(Role::Button, "Close")
        .last()
        .expect("the frame's close")
        .rect();
    let window = harness
        .query_all_by_role(Role::Dialog)
        .chain(harness.query_all_by_role(Role::AlertDialog))
        .next()
        .expect("the window's node")
        .rect();
    let end = platform::caption_style(harness.ctx.os()).end_margin();
    let half = FRAME / 2.0;
    let strip = egui::Rect::from_min_max(
        egui::pos2(window.left(), close.center().y - half),
        egui::pos2(close.right() + end, close.center().y + half),
    );
    assert_eq!(strip.height(), FRAME);
    let texts = painted(harness.output())
        .into_iter()
        .filter(|(_, at)| strip.expand(0.5).contains_rect(*at))
        .collect();
    (strip, texts)
}

#[test]
fn on_windows_and_linux_the_strip_shows_the_window_s_title_centred_and_clear_of_close() {
    let mut harness = settings_on(OperatingSystem::Nix, &[]);
    let (strip, texts_in_strip) = strip(&harness);
    // Settings' Find a setting stands in the strip too, at its end, its placeholder
    // painted there: the title is the one that is the window's name.
    let [(_, at)] = &titles_in(&texts_in_strip)[..] else {
        panic!("one title: {texts_in_strip:?}");
    };
    // Centred on the strip, both ways, and clear of the close by a gap.
    let close = harness
        .query_all_by_role_and_label(Role::Button, "Close")
        .last()
        .expect("the frame's close")
        .rect();
    assert!(
        (at.center().x - strip.center().x).abs() < 0.5,
        "{at:?} {strip:?}"
    );
    assert!(
        (at.center().y - strip.center().y).abs() < 0.5,
        "{at:?} {strip:?}"
    );
    let gap = Theme::default().spacing.l;
    assert!(at.right() + gap <= close.left(), "{at:?} {close:?}");
    // No node of its own: the window is named by its title once, a dialog, besides what
    // the page holds named so, and the close is still the last button. The Mac's window
    // is named for its page instead.
    let named = |harness: &Harness<'_, Bench>| -> Vec<Role> {
        harness
            .query_all_by_label("Settings")
            .map(|node| node.accesskit_node().role())
            .collect()
    };
    let mac = settings_on(OperatingSystem::Mac, &[]);
    assert_eq!(named(&harness)[0], Role::Dialog);
    assert_eq!(named(&harness)[1..], named(&mac)[..]);
    let last = harness
        .query_all_by_role(Role::Button)
        .last()
        .expect("buttons");
    assert_eq!(last.rect(), close);
    // A drag on the title moves the window.
    let from = at.center();
    harness.drag_at(from);
    harness.hover_at(from + egui::vec2(30.0, 0.0));
    harness.run();
    harness.drop_at(from + egui::vec2(30.0, 0.0));
    harness.run();
    let asked = &harness.state().asked;
    assert!(asked.iter().any(|d| d.gesture == Some(Gesture::Move)));
    assert!(!harness.state().closed());
    // The Mac's frame is the system's: the host draws no title, and the content none of
    // its own. Windows' strip is Linux's.
    let titles = |harness: &Harness<'_, Bench>| {
        painted(harness.output())
            .into_iter()
            .filter(|(text, _)| text == "Settings")
            .count()
    };
    assert_eq!(titles(&mac) + 1, titles(&harness));
    let windows = settings_on(OperatingSystem::Windows, &[]);
    assert_eq!(titles(&windows), titles(&harness));
    // The title is where Linux's is; Find a setting stands by the close, Windows' wider.
    assert_eq!(
        titles_in(&self::strip(&windows).1),
        titles_in(&texts_in_strip)
    );
}

/// The strip's texts that name the window, with where they are.
fn titles_in(texts: &[(String, egui::Rect)]) -> Vec<&(String, egui::Rect)> {
    texts
        .iter()
        .filter(|(text, _)| text == "Settings")
        .collect()
}

#[test]
fn a_title_too_long_for_the_strip_is_cut_short_of_the_close() {
    #[derive(Debug)]
    struct Long;
    impl Dialog for Long {
        fn id(&self) -> &'static str {
            "long"
        }
        fn title(&self, _: &egui::Context) -> String {
            "A title far too long for the narrow window it names".to_owned()
        }
        fn form(&self, _: OperatingSystem) -> Form {
            Form::Modal
        }
        fn look(&self, t: &apertrust_ui::Theme) -> Look {
            Look {
                background: t.colors.panel,
                margin: 0.0,
            }
        }
        fn keys(&self, _: OperatingSystem) -> Keys {
            Keys::default()
        }
        fn show(&mut self, ui: &mut egui::Ui) -> Asks {
            ui.allocate_exact_size(egui::vec2(240.0, 100.0), egui::Sense::hover());
            Asks::default()
        }
    }
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 200.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(|ui| {
            draw(ui, &mut Long);
        });
    harness.run();
    let close = harness.get_by_role_and_label(Role::Button, "Close").rect();
    let (strip, titles) = strip(&harness);
    let [(_, at)] = &titles[..] else {
        panic!("one title: {titles:?}");
    };
    let gap = Theme::default().spacing.l;
    assert!(at.left() >= strip.left() + gap - 0.5, "{at:?} {strip:?}");
    assert!(at.right() + gap <= close.left() + 0.5, "{at:?} {close:?}");
    let cut = harness
        .output()
        .shapes
        .iter()
        .any(|clipped| matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.elided));
    assert!(cut, "cut with …");
}

#[test]
fn on_linux_an_alert_s_strip_shows_no_title_since_its_body_starts_with_it() {
    let answer = Rc::new(Cell::new(None));
    let request = alert::Request::new("Overwrite?", "The old files go.")
        .button("Overwrite", alert::Role::Destructive)
        .button("Cancel", alert::Role::Cancel);
    let wake = egui::Context::default();
    let dialog = alert_dialog::AlertDialog::new(&request, Rc::clone(&answer), &wake);
    let mut harness = harness()
        .with_size(egui::vec2(480.0, 240.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, dialog: &mut alert_dialog::AlertDialog| {
                draw(ui, dialog);
            },
            dialog,
        );
    harness.run();
    let (_, texts) = strip(&harness);
    assert!(texts.is_empty(), "{texts:?}");
    let titles: Vec<_> = painted(harness.output())
        .into_iter()
        .filter(|(text, _)| text == "Overwrite?")
        .collect();
    assert_eq!(titles.len(), 1, "the body's alone: {titles:?}");
}

#[test]
fn a_frame_drawn_again_keeps_what_its_first_pass_asked_for() {
    let pass = |outputs: Vec<Output>, close, size, gesture| Drawn {
        outputs,
        close,
        size,
        unread: None,
        gesture,
    };
    let set = |id, value: &str| Output::Settings(settings_dialog::Change::Set(id, value.into()));
    // The first pass had the click and the press; the second, drawn, had none.
    let first = pass(
        vec![set("locale", "uk")],
        true,
        egui::vec2(600.0, 400.0),
        Some(Gesture::Move),
    );
    let second = pass(
        vec![set("theme", "light")],
        false,
        egui::vec2(640.0, 420.0),
        None,
    );
    assert_eq!(
        gathered(Some(first), second),
        pass(
            vec![set("locale", "uk"), set("theme", "light")],
            true,
            egui::vec2(640.0, 420.0),
            Some(Gesture::Move),
        )
    );
    // A frame of one pass is that pass.
    let only = pass(Vec::new(), false, egui::vec2(1.0, 1.0), None);
    assert_eq!(gathered(None, only.clone()), only);
}

#[test]
fn settings_in_its_modal_window_on_windows_and_linux_changes_at_once_and_closes() {
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        let mut harness = settings_on(os, &[]);
        harness.get_by_role_and_label(Role::Dialog, "Settings");
        harness
            .get_by_role_and_label(Role::ComboBox, "Theme")
            .click();
        harness.run();
        harness.get_by_label("Light").click();
        harness.run();
        assert_eq!(
            theme(&harness.ctx).colors,
            Theme::builtin(Builtin::Light).colors
        );
        harness
            .get_by_role_and_label(Role::ComboBox, "Language")
            .click();
        harness.run();
        // The new language widens Close, so egui draws that frame again, and the
        // change its first pass asked for is still handed on (issue #275).
        harness.get_by_label("Українська").click();
        harness.run();
        assert_eq!(
            harness.state().outputs(),
            [
                Output::Settings(settings_dialog::Change::Set("theme", "light".into())),
                Output::Settings(settings_dialog::Change::Set("locale", "uk".into())),
            ],
            "{os:?}"
        );
        // It speaks the new language on the next frame, and its Close closes it: the
        // first so named, since on Linux the frame's close comes after the content.
        assert!(!harness.state().closed());
        harness
            .query_all_by_label(&apertrust_ui::tr(&harness.ctx, "settings-close"))
            .next()
            .expect("Settings' Close")
            .click();
        harness.run();
        assert!(harness.state().closed(), "{os:?}");
        // Escape closes it too, as every modal dialog, once no list of its has it.
        let mut harness = settings_on(os, &[]);
        harness
            .get_by_role_and_label(Role::ComboBox, "Language")
            .click();
        harness.run();
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(!harness.state().closed(), "the list closed first: {os:?}");
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(harness.state().closed(), "{os:?}");
    }
}

#[test]
fn the_keys_a_dialog_leaves_alone_go_up_for_the_app_and_its_own_never_do() {
    let mut harness = settings_on(OperatingSystem::Windows, &[]);
    let unread = |harness: &Harness<'_, Bench>| -> Vec<Unread> {
        harness
            .state()
            .asked
            .iter()
            .filter_map(|d| d.unread.clone())
            .collect()
    };
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Q);
    harness.run();
    let up = unread(&harness);
    assert_eq!(up.len(), 1, "{up:?}");
    assert!(matches!(
        up[0].events[..],
        [egui::Event::Key {
            key: Key::Q,
            pressed: true,
            ..
        }]
    ));
    assert_eq!(up[0].os, OperatingSystem::Windows);
    // Escape is the dialog's own: it closes it, and goes nowhere else.
    harness.state_mut().asked.clear();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().closed());
    assert!(unread(&harness).is_empty());
}

/// A row `--conf` sets for this run is disabled, saying why under it, and choosing in
/// it changes nothing (decision 43).
#[test]
fn settings_set_by_conf_are_drawn_disabled_saying_why() {
    let mut harness = settings_on(OperatingSystem::Windows, &["theme=light", "locale=pl"]);
    let why = "Set by --conf for this run";
    for name in ["Theme", "Language"] {
        let label = harness.get_by_role_and_label(Role::Label, name);
        let said = label.accesskit_node().description();
        assert_eq!(said.as_deref(), Some(why), "{name}");
    }
    for name in ["Theme", "Language"] {
        let row = harness.get_by_role_and_label(Role::ComboBox, name);
        assert!(row.accesskit_node().is_disabled(), "{name}");
        row.click();
        harness.run();
    }
    assert!(harness.query_by_label("Українська").is_none());
    assert!(harness.state().outputs().is_empty());
}

#[test]
fn settings_in_its_window_is_a_dialog_named_settings_and_measures_itself() {
    let harness = settings_window();
    // The Mac names its window for the page shown; Windows and Linux, Settings.
    harness.get_by_role_and_label(Role::Dialog, "General");
    harness.get_by_role_and_label(Role::ComboBox, "Theme");
    harness.get_by_role_and_label(Role::ComboBox, "Language");
    let size = harness.state().asked.last().expect("drawn").size;
    // Its width, with no margin, and the height of the page's group shown, within the
    // tallest.
    assert_eq!(size.x, settings_dialog::WIDTH);
    assert!(size.y > 250.0 && size.y <= 640.0, "{size:?}");
}

#[test]
fn settings_in_its_window_applies_a_change_at_once_and_escape_leaves_it_open() {
    let mut harness = settings_window();
    harness
        .get_by_role_and_label(Role::ComboBox, "Theme")
        .click();
    harness.run();
    harness.get_by_label("Light").click();
    harness.run();
    let asked: Vec<Output> = harness
        .state()
        .asked
        .iter()
        .flat_map(|d| d.outputs.clone())
        .collect();
    assert_eq!(
        asked,
        [Output::Settings(settings_dialog::Change::Set(
            "theme",
            "light".into()
        ))]
    );
    // Its own context shows it at once.
    assert_eq!(
        theme(&harness.ctx).colors,
        Theme::builtin(Builtin::Light).colors
    );
    // Escape does nothing, as in the Mac's Settings windows, and there is no Close
    // button: the window's own and Cmd+W close it.
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.state().asked.iter().all(|d| !d.close));
    assert!(harness.query_by_label("Close").is_none());
}

#[test]
fn the_focus_goes_back_after_a_window_only_where_it_has_not_moved() {
    let (opener, other) = (egui::Id::unique("opener"), egui::Id::unique("other"));
    // A sheet or a modal window kept the main window's input from it: back to the
    // opener.
    assert_eq!(given_back(Form::Sheet, Some(opener), None), Some(opener));
    assert_eq!(
        given_back(Form::Modal, Some(opener), Some(other)),
        Some(opener)
    );
    // Beside Settings' window the user may have chosen another control, or none.
    assert_eq!(
        given_back(Form::Modeless, Some(opener), Some(opener)),
        Some(opener)
    );
    assert_eq!(given_back(Form::Modeless, Some(opener), Some(other)), None);
    assert_eq!(given_back(Form::Modeless, Some(opener), None), None);
    assert_eq!(given_back(Form::Modeless, None, Some(other)), None);
}

#[test]
fn only_a_modal_dialog_asked_over_a_modeless_window_closes_it_first() {
    let open = |form| {
        Some(Shown {
            form,
            focused: true,
        })
    };
    // Settings' modeless window on the Mac gives way to a sheet or a modal window.
    assert!(closes_first(open(Form::Modeless), Form::Modal));
    assert!(closes_first(open(Form::Modeless), Form::Sheet));
    // Another modeless one only brings it forward, and a modal one open stays.
    assert!(!closes_first(open(Form::Modeless), Form::Modeless));
    for form in [Form::Modal, Form::Sheet, Form::Modeless] {
        assert!(!closes_first(open(Form::Modal), form), "{form:?}");
        assert!(!closes_first(open(Form::Sheet), form), "{form:?}");
        assert!(!closes_first(None, form), "{form:?}");
    }
}

#[test]
fn a_window_goes_at_once_when_asked_to_close() {
    for window in [Form::Modeless, Form::Modal] {
        assert_eq!(step(Phase::Shown, window, true, false), Step::Gone);
        assert_eq!(
            step(Phase::Shown, window, false, false),
            Step::Stay(Phase::Shown)
        );
    }
}

#[test]
fn a_sheet_or_a_modal_window_keeps_the_main_window_s_input_and_a_modeless_one_not() {
    assert!(Form::Sheet.modal() && Form::Modal.modal() && !Form::Modeless.modal());
    let shown = |form| Shown {
        form,
        focused: false,
    };
    assert!(shown(Form::Modal).modal() && !shown(Form::Modeless).modal());
}

#[test]
fn a_sheet_slides_in_then_away_and_goes_only_once_appkit_has_returned() {
    let sheet = Form::Sheet;
    let beginning = Phase::Beginning { close: false };
    // Sliding in, AppKit's `beginSheet:` not returned: it stays, then shows.
    assert_eq!(step(beginning, sheet, false, false), Step::Stay(beginning));
    assert_eq!(
        step(beginning, sheet, false, true),
        Step::Stay(Phase::Shown)
    );
    // Shown, a close ends the sheet, and it stays until `endSheet:` has returned.
    assert_eq!(step(Phase::Shown, sheet, true, false), Step::EndSheet);
    assert_eq!(
        step(Phase::Ending, sheet, false, false),
        Step::Stay(Phase::Ending)
    );
    assert_eq!(step(Phase::Ending, sheet, false, true), Step::Gone);
    // A close asked on its way out changes nothing: it is ended once.
    assert_eq!(
        step(Phase::Ending, sheet, true, false),
        Step::Stay(Phase::Ending)
    );
}

#[test]
fn a_close_asked_while_a_sheet_slides_in_waits_for_it_to_arrive() {
    let sheet = Form::Sheet;
    let beginning = Phase::Beginning { close: false };
    let held = Phase::Beginning { close: true };
    // Asked as it slides in: held, never ended before `beginSheet:` returns.
    assert_eq!(step(beginning, sheet, true, false), Step::Stay(held));
    assert_eq!(step(held, sheet, false, false), Step::Stay(held));
    // Then ended as soon as it has arrived, with no frame shown between.
    assert_eq!(step(held, sheet, false, true), Step::EndSheet);
    // Asked in the same callback that sees it arrive: ended at once too.
    assert_eq!(step(beginning, sheet, true, true), Step::EndSheet);
}

/// A dialog's window as the host draws it, with no window: its context, its dialog, the
/// size it is given, the size its last frame measured, and the frames it drew, each the
/// shapes it painted.
struct Drawing {
    ctx: egui::Context,
    dialog: settings_dialog::Settings,
    size: egui::Vec2,
    measured: egui::Vec2,
    frames: Vec<String>,
}

impl Drawing {
    /// One frame at the window's size, a 60th of a second after the last, as
    /// [`Open::paint`] draws it.
    fn paint(&mut self) -> Drawn {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.frames.len() as f64 / 60.0),
            focused: true,
            ..egui::RawInput::default()
        };
        let mut drawn = None;
        let mut output = self.ctx.run_ui(input, |ui| {
            drawn = Some(gathered(drawn.take(), draw(ui, &mut self.dialog)));
        });
        output.textures_delta.clear();
        self.frames.push(format!("{:?}", output.shapes));
        let drawn = drawn.expect("drawn");
        self.measured = drawn.size;
        drawn
    }

    /// The window given the size its last frame measured, as [`Open::fit`] gives it.
    fn fit(&mut self) -> bool {
        let size = self.measured.ceil();
        std::mem::replace(&mut self.size, size) != size
    }
}

/// Settings opens on General, whose rows need its page's scroll bar, here on Linux under
/// Wayland: the frame its window shows first, its last drawn before it shows, is every
/// frame after it, rather than its rows moving aside as egui slides the scroll bar in over
/// the first frames; its animations are the theme's again once it shows.
#[test]
fn settings_shows_its_first_frame_as_it_settles() {
    let ctx = hosted(OperatingSystem::Nix, true);
    apertrust_ui::set_locale(&ctx, apertrust_ui::Locale::EnGb);
    let (keeper, _) = Keeper::nowhere();
    let mut window = Drawing {
        ctx: ctx.clone(),
        dialog: settings_dialog::Settings::new(&keeper, true),
        // The host's first guess.
        size: egui::vec2(400.0, 300.0),
        measured: egui::Vec2::ZERO,
        frames: Vec::new(),
    };
    first_frames(&mut window, &ctx, Drawing::paint, Drawing::fit);
    let before = window.frames.len();
    assert!(before <= FIRST_FRAMES, "{before} frames before it shows");
    let shown = window.frames.last().cloned().expect("drawn");
    let animation = Theme::default().motion.open_ms / 1000.0;
    assert_eq!(ctx.global_style().animation_time, animation);
    for _ in 0..12 {
        window.paint();
    }
    for (n, frame) in window.frames[before..].iter().enumerate() {
        assert!(*frame == shown, "frame {n} after it shows differs");
    }
}
