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

//! Import's window, and Import inside the main window.

use super::*;

/// A stub task (decisions 86, 113 and 114): three photos of a card and, in its column, a
/// text field row, drawn by the design system's frame in either form; how often its
/// primary button was pressed, and the job it reports started on its first frame.
struct StubSheet {
    count: usize,
    checks: apertrust_ui::components::Checks,
    pressed: std::rc::Rc<std::cell::Cell<usize>>,
    started: Option<u64>,
}

impl StubSheet {
    fn new(count: usize, pressed: &std::rc::Rc<std::cell::Cell<usize>>) -> StubSheet {
        let mut checks = apertrust_ui::components::Checks::new(count);
        checks.set_active((count > 0).then_some(0));
        StubSheet {
            count,
            checks,
            pressed: std::rc::Rc::clone(pressed),
            started: None,
        }
    }
}

impl task::Content for StubSheet {
    fn id(&self) -> &'static str {
        "import"
    }

    fn title(&self, _ctx: &egui::Context) -> String {
        "Import · CARD".to_owned()
    }

    fn least(&self) -> egui::Vec2 {
        egui::vec2(500.0, 560.0)
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        place: task::Place,
        given: &task::Given<'_>,
        _send: &mut SendCommand<'_>,
    ) -> task::Shown {
        use apertrust_ui::components::{Sheet, SheetCell, TextFieldRow};
        let names: Vec<String> = (0..self.count)
            .map(|i| format!("DSCF{}.RAF", 1001 + i))
            .collect();
        let check_names: Vec<String> = names.iter().map(|n| format!("Import {n}")).collect();
        let checks = &self.checks;
        let count = self.count;
        let out = Sheet::new(
            "Import · CARD",
            "Import, CARD",
            count,
            checks.active(),
            |i| SheetCell {
                name: &names[i],
                picture: None,
                no_preview: true,
                checked: checks.is_checked(i),
                check_name: &check_names[i],
                check_description: "",
                dimmed: false,
                mark: None,
                tip: None,
            },
        )
        .column(place.column, place.at_start)
        .order(place.order)
        .primary("Import 3 photos", None)
        .in_window(given.in_window)
        .corner_radius(given.radius)
        .show(ui, |ui, returned| {
            let name = TextFieldRow::new(egui::Id::unique("stub name"), "Import name", "").show(ui);
            returned.0 |= name.returned;
        });
        if let Some(gesture) = out.gesture {
            self.checks.apply(gesture);
        }
        self.pressed
            .set(self.pressed.get() + usize::from(out.primary));
        task::Shown {
            closed: out.close,
            column: out.column,
            started: self.started.take(),
            ..task::Shown::default()
        }
    }
}

/// The dialog `host` holds open, drawn on `os` in a window of `size` points as the host
/// draws it each frame: what it asks goes to the host's outputs, the keys it leaves
/// alone among them, and its close asks the host to close it.
fn hosted_window(
    host: &FakeHost,
    os: OperatingSystem,
    size: egui::Vec2,
) -> Harness<'static, FakeHost> {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_os(os)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, host: &mut FakeHost| {
                let mut hosted = host.0.borrow_mut();
                let Some(dialog) = hosted.dialog.as_mut() else {
                    return;
                };
                let drawn = dialog_host::draw(ui, dialog.as_mut());
                hosted.outputs.extend(drawn.outputs);
                hosted
                    .outputs
                    .extend(drawn.unread.map(dialog_host::Output::Keys));
                hosted.closing |= drawn.close;
            },
            host.clone(),
        );
    harness.run();
    harness
}

/// The task window for `content` the shell of `harness` makes, as `App::open_task`
/// makes it, its commands recorded in `sent`, opened in its host.
fn open_task(
    harness: &mut Harness<'static, Dialogged>,
    content: Box<dyn task::Content>,
    sent: &std::rc::Rc<std::cell::RefCell<Vec<Command>>>,
) {
    let ctx = harness.ctx.clone();
    let window = (harness.state().shell).task_window(content, recording(sent), &ctx);
    harness.state_mut().dialogs.open(window, None, &ctx);
    harness.step();
}

/// Decision 86: a grid taller than its window scrolls with the wheel over it: the sheet
/// takes the window's whole content, so the wheel reaches its grid.
#[test]
fn a_task_window_s_grid_taller_than_it_scrolls_with_the_wheel() {
    let host = FakeHost::on(OperatingSystem::Nix);
    let mut harness = dialogged(host.clone());
    harness.run();
    let stub = StubSheet::new(200, &std::rc::Rc::default());
    open_task(&mut harness, Box::new(stub), &std::rc::Rc::default());
    let mut window = hosted_window(&host, OperatingSystem::Nix, egui::vec2(1024.0, 720.0));
    window.run();
    let first = window.get_by_role_and_label(Role::ListItem, "DSCF1001.RAF");
    let top = first.rect().top();
    window.hover_at(first.rect().center());
    window.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -400.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    window.run_steps(30);
    let moved = (window.query_by_role_and_label(Role::ListItem, "DSCF1001.RAF"))
        .is_none_or(|first| first.rect().top() < top - 100.0);
    assert!(moved, "the grid scrolled");
}

/// Decisions 85 and 113: the Import window lists its source as it opens, and closing
/// it, however it goes, sends `CancelListing` for that listing through its sender,
/// once: Esc and Cmd+W in its window, Close Window with it focused and Quit.
#[test]
fn closing_the_import_window_cancels_its_listing_once_however_it_goes() {
    use apertrust_engine::session::LibraryCommand;
    let source = import::Source {
        folder: PathBuf::from("/Volumes/EOS_DIGITAL"),
        name: "EOS_DIGITAL".to_owned(),
        card: true,
    };
    for way in ["escape", "cmd-w", "close window", "quit"] {
        let host = FakeHost::on(OperatingSystem::Mac);
        let mut harness = dialogged(host.clone());
        harness.run();
        let sent = std::rc::Rc::default();
        let sheet = import::ImportSheet::new(Some(source.clone()), Default::default());
        open_task(&mut harness, Box::new(sheet), &sent);
        let mut window = hosted_window(&host, OperatingSystem::Mac, egui::vec2(1024.0, 720.0));
        let listing = (sent.borrow().iter()).position(|command| {
            matches!(command, Command::Library(LibraryCommand::ListSource { .. }))
        });
        let listing = listing.expect("listed") as u64 + 1;
        match way {
            "escape" => window.key_press(Key::Escape),
            "cmd-w" => window.key_press_modifiers(Modifiers::COMMAND, Key::W),
            "close window" => press_action(&mut harness, ActionId::CLOSE_WINDOW),
            _ => press_action(&mut harness, ActionId::QUIT),
        }
        window.run();
        assert!(host.0.borrow().closing, "{way}");
        assert!(!closing(&harness), "the main window stays: {way}");
        host.gone(None);
        harness.step();
        window.run();
        let cancel = Command::Library(LibraryCommand::CancelListing { listing });
        let cancels = sent.borrow().iter().filter(|c| **c == cancel).count();
        assert_eq!(cancels, 1, "{way}");
    }
}

/// Decisions 86 and 113: under the Import window the main window rests as under any
/// modal dialog: the Toolbar's actions, the view's keys and what opens a dialog, Import…
/// itself among them, do nothing, while the jobs stay live.
#[test]
fn under_the_import_window_the_main_window_rests_as_under_any_modal_dialog() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().photo = true;
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::I);
    harness.run();
    harness.run();
    assert!(harness.state().host.0.borrow().dialog.is_some(), "open");
    let guides = harness.get_by_role_and_label(Role::Button, "Guides");
    assert!(guides.accesskit_node().is_disabled());
    let tab = harness.state().shell.panel_tab;
    for (modifiers, key) in [
        (Modifiers::NONE, Key::G),
        (Modifiers::COMMAND, Key::Num1),
        (Modifiers::COMMAND, Key::E),
        (Modifiers::COMMAND, Key::I),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run();
    }
    assert!(!harness.state().shell.guides);
    assert_eq!(harness.state().shell.panel_tab, tab);
    let pressed = &harness.state().pressed;
    assert!(!pressed.contains(&ActionId::EXPORT), "{pressed:?}");
    assert_eq!(
        pressed.iter().filter(|id| **id == ActionId::IMPORT).count(),
        1,
        "Import… once"
    );
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::J);
    harness.run();
    assert!(harness.state().pressed.contains(&ActionId::SHOW_JOBS));
    let state = harness.state().state(&harness.ctx);
    assert!(state.dialog && state.modal && state.dialog_window);
}

/// Decision 85: an import's destination opens as a way in: the photo open closed first,
/// which saves its edit, the root opened, a recent once its `Opened` comes, and over two
/// days taken the first chosen only then, so the root's open is neither cancelled nor
/// filtered; no photo last active there reopens. A cancel that landed one photo opens
/// its folder; an import that landed none opens nothing and sends nothing.
#[test]
fn an_import_s_destination_opens_as_a_way_in_with_the_first_day_chosen_once_open() {
    let (mut m, mut sent, mut remembered, _) = at_with_its_photo();
    let base = PathBuf::from("/photos/Apertrust");
    let landed = [
        base.join("20261116_Trip/B.RAF"),
        base.join("20261115_Trip/A.RAF"),
    ];
    let before = sent.len();
    let mut pending = open_destination(
        &landed,
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    let open_root = Command::Library(LibraryCommand::Open(Source::Folder(base.clone())));
    assert_eq!(sent[before..before + 2], [Command::Close, open_root]);
    let first = base.join("20261115_Trip");
    assert_eq!(pending, Some((base.clone(), first.clone())));
    assert!(remembered.waiting.is_none());
    // Nothing is chosen while the root opens.
    assert_eq!(destination_opened(&mut pending, &m), None);
    let opened = m.apply(folder_opened(before as u64 + 2, &base));
    assert!(
        opened.contains(&Reaction::FolderOpened(base.clone())),
        "{opened:?}"
    );
    assert_eq!(destination_opened(&mut pending, &m), Some(first.clone()));
    assert_eq!(pending, None);
    // The first day chosen opens no photo once listed, even one active there this run.
    let photo = first.join("A.RAF");
    remembered.photos.insert(first.clone(), photo.clone());
    let chosen = sent.len() as u64 + 1;
    choose_first_day(
        first.clone(),
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    let choose = Command::Library(LibraryCommand::Open(Source::Folder(first.clone())));
    assert_eq!(sent[chosen as usize - 1], choose);
    m.apply(folder_opened(chosen, &first));
    m.apply(listed(chosen, &["A.RAF"], true));
    remembered.restore(&mut m, &mut sender(&mut sent));
    assert!(!sent.contains(&Command::Open(photo)), "{sent:?}");

    // A cancel after one photo: its folder opens, nothing to choose after.
    let (mut m, mut sent, mut remembered, _) = at_with_its_photo();
    let wedding = base.join("20261115_Wedding");
    let pending = open_destination(
        &[wedding.join("A.RAF")],
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!(pending, None);
    let open = Command::Library(LibraryCommand::Open(Source::Folder(wedding)));
    assert!(sent.contains(&open));

    // Nothing landed: the folder open stays, nothing sent.
    let (mut m, mut sent, mut remembered, at) = at_with_its_photo();
    let before = sent.len();
    let none = open_destination(
        &[],
        None,
        &mut remembered,
        &mut any_zoom(),
        &mut m,
        &mut sender(&mut sent),
    );
    assert_eq!((none, sent.len()), (None, before));
    assert_eq!(m.folder.root(), Some(at.as_path()));
}

/// Decision 85: Try again on an import lands photos whose destination opens, its copies
/// kept by its own number; Try again on an export does not.
#[test]
fn try_again_on_an_import_keeps_its_copies() {
    let ids = crate::testing::jobs::ids(2);
    let mut jobs = jobs::Mirror::new(None);
    jobs.apply(&crate::testing::jobs::import_added(ids[0], 3, 7, None));
    let export = apertrust_base::jobs::Queue::UserExport;
    jobs.apply(&crate::testing::jobs::added(ids[1], export, Some(8)));
    assert!(lands(&Command::RetryJob { job: ids[0] }, &jobs));
    assert!(!lands(&Command::RetryJob { job: ids[1] }, &jobs));
    assert!(!lands(&Command::Close, &jobs));
}

/// Decision 85: an import that ended having landed photos opens their folder; over two
/// days taken, their deepest common folder with the first day's chosen; one that
/// landed nothing opens nothing.
#[test]
fn an_import_opens_its_destination_where_a_photo_landed() {
    let wedding = Path::new("/Users/anna/Pictures/Apertrust/20261115_Wedding");
    let landed = [wedding.join("DSCF1011.RAF"), wedding.join("DSCF1012.RAF")];
    assert_eq!(destination(&landed), Some((wedding.to_owned(), None)));
    // A cancel after one photo landed opens it too.
    assert_eq!(destination(&landed[..1]), Some((wedding.to_owned(), None)));
    let base = Path::new("/Users/anna/Pictures/Apertrust");
    let days = [
        base.join("20261116_Trip/B.RAF"),
        base.join("20261115_Trip/A.RAF"),
    ];
    assert_eq!(
        destination(&days),
        Some((base.to_owned(), Some(base.join("20261115_Trip"))))
    );
    assert_eq!(destination(&[]), None);
}

/// Decision 85: while a card with new photos is in, the Toolbar's Import…, labels on or
/// off, and Collections' carry the accent dot at their top end, the card's words their
/// description, which screen readers hear once from a polite live region;
/// the card out, or every photo on it imported, takes the dot away.
#[test]
fn import_carries_a_dot_while_a_card_with_new_photos_is_in() {
    let says = "EOS_DIGITAL: 214 new photos";
    let card_in = |new| LibraryEvent::CardIn {
        mount_point: PathBuf::from("/Volumes/EOS_DIGITAL"),
        name: "EOS_DIGITAL".to_owned(),
        new,
    };
    // The mirror's cards into the shell, as `App::drain` takes them.
    let tell = |harness: &mut Harness<'static, Bench>, cards: &mut import::cards::Cards, event| {
        cards.apply(&event);
        harness.state_mut().shell.card = cards.marked().cloned();
        harness.run_steps(2);
    };
    // The accent dots drawn in the last frame, by their centres.
    let dots = |harness: &Harness<'static, Bench>| -> Vec<egui::Pos2> {
        let accent = theme(&harness.ctx).colors.accent;
        (harness.output().shapes.iter())
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(c) if c.fill == accent && c.radius == 3.0 => Some(c.center),
                _ => None,
            })
            .collect()
    };
    let described = |node: &egui_kittest::Node<'_>| node.accesskit_node().description();
    for labels in [true, false] {
        let mut harness = bench(OperatingSystem::Mac);
        harness.state_mut().shell.toolbar_labels = labels;
        harness.state_mut().shell.panel_tab = PHOTOS;
        harness.run_steps(2);
        assert!(dots(&harness).is_empty(), "{labels}");
        let mut cards = import::cards::Cards::default();
        tell(&mut harness, &mut cards, card_in(214));
        let toolbar = on_toolbar(&harness, "Import…").expect("drawn");
        assert_eq!(described(&toolbar).as_deref(), Some(says), "{labels}");
        let (bar, top) = (toolbar.rect(), toolbar.rect().top());
        let bar_dot = dots(&harness).into_iter().find(|dot| bar.contains(*dot));
        // At the icon's top end: in the button's upper half, past its middle.
        let bar_dot = bar_dot.expect("the Toolbar's dot");
        assert!(
            bar_dot.y < bar.center().y && bar_dot.x > bar.center().x,
            "{labels}"
        );
        let buttons = harness.query_all_by_role_and_label(Role::Button, "Import…");
        let collections = buttons.into_iter().find(|b| b.rect().top() > top + 1.0);
        let collections = collections.expect("Collections' Import…");
        assert_eq!(described(&collections).as_deref(), Some(says));
        let rect = collections.rect();
        assert!(dots(&harness).contains(&rect.right_top()), "{labels}");
        // Said once, politely, from the live region.
        let live = |harness: &Harness<'static, Bench>| {
            (harness.query_all_by_role_and_label(Role::Status, says)).count()
        };
        assert_eq!(live(&harness), 1);
        // Every photo on it imported: no dot, nothing said.
        tell(&mut harness, &mut cards, card_in(0));
        assert!(dots(&harness).is_empty(), "{labels}");
        let toolbar = on_toolbar(&harness, "Import…").expect("drawn");
        assert_ne!(described(&toolbar).as_deref(), Some(says));
        assert_eq!(live(&harness), 0);
        // New photos again, then the card out.
        tell(&mut harness, &mut cards, card_in(3));
        assert_eq!(dots(&harness).len(), 2, "{labels}");
        let out = LibraryEvent::CardOut {
            mount_point: PathBuf::from("/Volumes/EOS_DIGITAL"),
        };
        tell(&mut harness, &mut cards, out);
        assert!(dots(&harness).is_empty(), "{labels}");
    }
}

/// File › Import…'s item in the menu `shell` builds in `state`.
fn file_import(shell: &Shell, ctx: &egui::Context, state: &State) -> popup::Item {
    let lists = menus::Lists {
        recents: &[],
        workspaces: &[],
    };
    let anchor = egui::Rect::NOTHING;
    let menu = menus::request(ctx, &shell.keymap, state, lists, &shell.steps, anchor);
    (menu.entries.iter())
        .filter_map(|entry| match entry {
            popup::Entry::Submenu(menu) => Some(menu),
            _ => None,
        })
        .flat_map(|menu| &menu.entries)
        .find_map(|entry| match entry {
            popup::Entry::Item(item) if item.id == ActionId::IMPORT.0 => Some(item.clone()),
            _ => None,
        })
        .expect("File › Import…")
}

/// Decisions 86 and 113: Ctrl+I, File › Import… and the Toolbar's Import… open the
/// Import window, a modal task window of the host's, in one photo and folder mode alike,
/// acting on nothing open; under it the action, its menu item and its button are
/// disabled, saying why.
#[test]
fn ctrl_i_file_import_and_the_toolbar_open_the_import_window() {
    for way in ["keys", "menu", "toolbar"] {
        let mut harness = bench(OperatingSystem::Nix);
        harness.state_mut().photo = true;
        harness.run();
        let state = harness.state().state(&harness.ctx);
        let item = file_import(&harness.state().shell, &harness.ctx, &state);
        assert!(item.enabled, "{way}");
        match way {
            "keys" => harness.key_press_modifiers(Modifiers::COMMAND, Key::I),
            "menu" => {
                let ctx = harness.ctx.clone();
                let bench = harness.state_mut();
                let state = bench.state(&ctx);
                bench.shell.run(ActionId::IMPORT, &state, &ctx, &[]);
            }
            _ => harness
                .get_by_role_and_label(Role::Button, "Import…")
                .click(),
        }
        harness.run();
        harness.run();
        {
            let hosted = harness.state().host.0.borrow();
            let dialog = hosted.dialog.as_ref().expect(way);
            assert_eq!(dialog.id(), "import", "{way}");
            let form = hosted.shown.map(|shown| shown.form);
            assert_eq!(form, Some(dialog_host::Form::Modal), "{way}");
        }
        let state = harness.state().state(&harness.ctx);
        let action = actions::action(ActionId::IMPORT).expect("declared");
        assert!(!action.enabled(&state), "{way}");
        assert_eq!(
            actions::why_unavailable(ActionId::IMPORT, &state),
            Some("action-import-modal")
        );
        assert!(!file_import(&harness.state().shell, &harness.ctx, &state).enabled);
    }
}

/// Decision 86: the sheet's own keys reach it in its window: Return on its grid presses
/// its primary button, Return in its text field row too, and Esc closes the window.
#[test]
fn the_import_window_s_keys_reach_its_sheet_and_esc_closes_it() {
    let host = FakeHost::on(OperatingSystem::Nix);
    let mut harness = dialogged(host.clone());
    harness.run();
    let pressed = std::rc::Rc::new(std::cell::Cell::new(0));
    let stub = StubSheet::new(3, &pressed);
    open_task(&mut harness, Box::new(stub), &std::rc::Rc::default());
    let mut window = hosted_window(&host, OperatingSystem::Nix, egui::vec2(1024.0, 720.0));
    window.run();
    window.key_press(Key::Enter);
    window.run();
    assert_eq!(pressed.get(), 1);
    window
        .get_by_role_and_label(Role::TextInput, "Import name")
        .focus();
    window.run();
    window.key_press(Key::Enter);
    window.run();
    assert_eq!(pressed.get(), 2);
    assert!(!host.0.borrow().closing);
    window.key_press(Key::Escape);
    window.run();
    assert!(host.0.borrow().closing);
}

/// Decision 85: Open Import opens Import by itself where Import… can run and no window
/// of the host's is up, the start window included; never under a dialog, a task window
/// or a sheet, beside a modeless dialog (Settings on the Mac), focused or not, nor while
/// an alert or the open dialog asks; the jobs and the log windows are no dialog's.
#[test]
fn import_opens_by_itself_only_where_nothing_is_up() {
    use dialog_host::Form;
    let state = crate::testing::actions::everything();
    assert!(import_free(&state, None));
    assert!(import_free(&in_start(state), None));
    for form in [Form::Modal, Form::Sheet, Form::Modeless] {
        for focused in [true, false] {
            let shown = Some(dialog_host::Shown { form, focused });
            let state = with_dialogs(state, false, shown);
            assert!(!import_free(&state, shown), "{form:?} {focused}");
        }
    }
    assert!(!import_free(&with_dialogs(state, true, None), None));
}

/// Decision 113: with a task window focused, as the host reports it, exactly these
/// actions stay available: the jobs and the log windows, leaving, Close Window, which
/// closes the task window, and the interface's size.
#[test]
fn under_a_focused_task_window_exactly_the_allowed_actions_stay_available() {
    let shown = dialog_host::Shown {
        form: dialog_host::Form::Modal,
        focused: true,
    };
    let state = with_dialogs(crate::testing::actions::everything(), false, Some(shown));
    assert!(state.dialog && state.modal && state.dialog_window);
    let available: BTreeSet<&str> = (actions::all())
        .filter(|action| action.enabled(&state))
        .map(|action| action.id.0)
        .collect();
    let allowed: BTreeSet<&str> = [
        ActionId::SHOW_JOBS,
        ActionId::SHOW_LOG,
        ActionId::QUIT,
        ActionId::RESTART,
        ActionId::CLOSE_WINDOW,
        ActionId::SCALE_UP,
        ActionId::SCALE_DOWN,
        ActionId::SCALE_RESET,
    ]
    .map(|id| id.0)
    .into();
    assert_eq!(available, allowed);
}

/// Decision 86: the Import window's column width is kept as its edge moves, in
/// `import.column_width`, and a window opened next draws its column at it.
#[test]
fn the_import_window_s_column_width_is_kept() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let mut harness = dialogged(host.clone());
    harness.run();
    let stub = StubSheet::new(3, &std::rc::Rc::default());
    open_task(&mut harness, Box::new(stub), &std::rc::Rc::default());
    let mut window = hosted_window(&host, OperatingSystem::Mac, egui::vec2(1024.0, 720.0));
    let edge = window.get_by_role_and_label(Role::Splitter, "Tool column width");
    edge.focus();
    window.run();
    window.key_press(Key::ArrowLeft);
    window.run();
    harness.step();
    assert_eq!(harness.state().shell.sheet_column, 450.0);
    let kept = harness.state().shell.to_settings(&harness.ctx);
    assert_eq!(kept.sheet_column, 450.0);
    let ctx = harness.ctx.clone();
    let next = StubSheet::new(3, &std::rc::Rc::default());
    let send = recording(&std::rc::Rc::default());
    let next = harness
        .state()
        .shell
        .task_window(Box::new(next), send, &ctx);
    assert!(format!("{next:?}").contains("column: 450.0"), "{next:?}");
}

/// Decision 113: none kept, the Import window opens at 85% of a 1440 by 900 main
/// window; the size it is left at is kept in whole points, in `import.window_size`, and
/// a window opened next opens at it, never below the content's least.
#[test]
fn the_import_window_s_size_is_kept() {
    use dialog_host::Dialog;
    let host = FakeHost::on(OperatingSystem::Mac);
    let mut harness = dialogged(host.clone());
    harness.set_size(egui::vec2(1440.0, 900.0));
    harness.run();
    let opening = |harness: &Harness<'static, Dialogged>| {
        let stub = StubSheet::new(3, &std::rc::Rc::default());
        let send = recording(&std::rc::Rc::default());
        let shell = &harness.state().shell;
        let window = shell.task_window(Box::new(stub), send, &harness.ctx);
        window.resize().map(|resize| resize.size)
    };
    assert_eq!(opening(&harness), Some(egui::vec2(1224.0, 765.0)));
    let left = egui::vec2(1100.4, 699.6);
    let sized = dialog_host::Output::Task("import", task::Asked::Sized(left));
    host.0.borrow_mut().outputs.push(sized);
    harness.step();
    assert_eq!(
        harness.state().shell.import_window.size,
        Some([1100.0, 700.0])
    );
    let kept = harness.state().shell.to_settings(&harness.ctx);
    assert_eq!(kept.import_window.size, Some([1100.0, 700.0]));
    assert_eq!(opening(&harness), Some(egui::vec2(1100.0, 700.0)));
    // A size kept below the least, as a file edited by hand may hold, opens at the least.
    harness.state_mut().shell.import_window.size = Some([300.0, 200.0]);
    assert_eq!(opening(&harness), Some(egui::vec2(500.0, 560.0)));
}

/// Decision 113: the job a task window started is noted before the frame's events are
/// drained, so its `Added` finds it the app's own: the jobs window opens for it and
/// Quit's wait ends with it. What else the window asked waits for `take_dialogs`, in
/// order. Read after its `Added`, the job would hold Quit for ever.
/// The Import window's folder chooser answers the window that asked alone: none asked
/// counts as open, and a window gone or replaced by a later one no longer is.
#[test]
fn the_folder_chooser_answers_only_the_window_that_asked() {
    assert!(asker_open(None));
    let asker = std::rc::Rc::new(std::cell::Cell::new(true));
    assert!(asker_open(Some(&asker)));
    asker.set(false);
    assert!(!asker_open(Some(&asker)));
}

#[test]
fn a_job_a_task_window_started_is_taken_before_the_frame_s_events() {
    let asked = vec![
        dialog_host::Output::Task("import", task::Asked::Column(320.0)),
        dialog_host::Output::Task("import", task::Asked::Started(7)),
    ];
    let host = FakeHost::default();
    host.0.borrow_mut().outputs = asked;
    let mut dialogs = dialog_host::AppDialogs::new(host);
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let mut jobs = jobs::Mirror::new(None);
    // As `App::logic` takes them, before the drain.
    for number in dialogs.started() {
        shell.note_started(number, &mut jobs);
    }
    assert_eq!(jobs.running().waiting, 1, "Quit waits for it");
    assert!(shell.landed.contains_key(&7), "its copies kept");
    let ids = crate::testing::jobs::ids(1);
    let added = crate::testing::jobs::import_added(ids[0], 3, 7, None);
    assert_eq!(jobs.apply(&added), jobs::Show::Open);
    assert_eq!(jobs.running().waiting, 0);
    let ctx = egui::Context::default();
    let state = shell.state(&ctx, true, true);
    let taken = take_dialogs(&mut shell, &mut dialogs, &state, &ctx);
    assert_eq!(taken.tasks, [("import", task::Asked::Column(320.0))]);
    // Its `Added` read first, as a drain before the windows' outputs would read it.
    let mut late = jobs::Mirror::new(None);
    late.apply(&added);
    late.starting(7);
    assert_eq!(late.running().waiting, 1);
}

/// The Import sheet inside the main window of the bench, handed what the app hands it.
impl crate::testing::import::Told for Harness<'static, Bench> {
    fn receive(&mut self, event: apertrust_engine::session::LibraryEvent) {
        let inside = (self.state_mut().shell.inside.as_mut()).expect("open inside");
        inside.hand(task::Handed::Library(event));
    }
    fn frame(&mut self) {
        self.run();
    }
    fn sent(&self) -> Vec<Command> {
        self.state().task_sent.borrow().clone()
    }
}

/// The bench on `os`, `size` points large in `which`, Import set to open inside the
/// main window (`import.window`), with `content` asked for as Import… asks for it,
/// opened there.
fn inside_bench(
    os: OperatingSystem,
    size: egui::Vec2,
    which: Builtin,
    content: Box<dyn task::Content>,
) -> Harness<'static, Bench> {
    let settings = Settings {
        import_opens: components::ImportWindow::Inside,
        ..Settings::default()
    };
    let mut harness = bench_in(os, &settings, size, Theme::builtin(which), 1.0);
    harness.run();
    harness.state_mut().shell.task = Some(content);
    harness.run();
    assert!(harness.state().shell.inside.is_some(), "opened inside");
    harness
}

/// The Import sheet on `EOS_DIGITAL`, which a Close or one Esc closes, its listing
/// cancelled as it goes.
fn eos_digital() -> import::ImportSheet {
    let source = import::Source {
        folder: PathBuf::from("/Volumes/EOS_DIGITAL"),
        name: "EOS_DIGITAL".to_owned(),
        card: true,
    };
    import::ImportSheet::new(Some(source), Default::default())
}

/// Decision 114: the ready Import sheet inside the main window, inset over the dimmed
/// view below the Toolbar, its heading in the sheet bar: at 1440 by 900 and 1024 by 640,
/// in the dark and light themes. The panel is 1392 and 976 points across, 24 round it.
#[test]
fn import_inside_the_main_window_looks_as_its_snapshots_show() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        for (size, across) in [((1440.0, 900.0), 1392.0), ((1024.0, 640.0), 976.0)] {
            let sheet = crate::testing::import::on_card();
            let size = egui::Vec2::from(size);
            let mut harness = inside_bench(OperatingSystem::Nix, size, which, Box::new(sheet));
            crate::testing::import::ready_in(&mut harness);
            harness.run();
            let region = harness.get_by_role_and_label(Role::Region, "Import, EOS_DIGITAL");
            assert_eq!(region.rect().width(), across, "{size:?}");
            harness.get_by_role_and_label(Role::Dialog, "Import, EOS_DIGITAL");
            results.add(harness.try_snapshot(format!("import-inside-{name}-{}", size.x)));
        }
    }
}

/// Decisions 85 and 114: Import inside the main window lists its source as it opens,
/// and closing it, however it goes, sends `CancelListing` for that listing through its
/// sender once: Esc, its Close, Cmd+W, the window's close button and Quit, which then
/// leaves; the main window stays but for Quit, and nothing reaches the host.
#[test]
fn closing_import_inside_the_main_window_cancels_its_listing_once_however_it_goes() {
    use apertrust_engine::session::LibraryCommand;
    for way in ["escape", "close", "cmd-w", "close button", "quit"] {
        let os = OperatingSystem::Mac;
        let size = egui::vec2(1440.0, 900.0);
        let mut harness = inside_bench(os, size, Builtin::Dark, Box::new(eos_digital()));
        assert!(harness.state().host.0.borrow().dialog.is_none(), "{way}");
        let listing = (harness.state().task_sent.borrow().iter()).position(|command| {
            matches!(command, Command::Library(LibraryCommand::ListSource { .. }))
        });
        let listing = listing.expect("listed") as u64 + 1;
        match way {
            "escape" => harness.key_press(Key::Escape),
            "close" => harness.get_by_role_and_label(Role::Button, "Close").click(),
            "cmd-w" => harness.key_press_modifiers(Modifiers::MAC_CMD, Key::W),
            "close button" => {
                let mut input = egui::RawInput::default();
                let viewport = input.viewports.entry(input.viewport_id).or_default();
                viewport.events.push(egui::ViewportEvent::Close);
                let ctx = harness.ctx.clone();
                let shell = &mut harness.state_mut().shell;
                close_inside_first(shell, &mut input, false, &ctx);
                assert!(!input.viewport().close_requested(), "the close taken");
            }
            _ => harness.key_press_modifiers(Modifiers::MAC_CMD, Key::Q),
        }
        harness.run();
        harness.run();
        assert!(harness.state().shell.inside.is_none(), "{way}");
        assert_eq!(harness.state().shell.leaving, way == "quit", "{way}");
        let cancel = Command::Library(LibraryCommand::CancelListing { listing });
        let sent = harness.state().task_sent.borrow().clone();
        let cancels = sent.iter().filter(|c| **c == cancel).count();
        assert_eq!(cancels, 1, "{way}");
    }
}

/// Decision 114: inside the main window, the Toolbar's actions are drawn as without it,
/// never greyed, and take no press; the view's keys and what opens a dialog rest; a
/// press on the scrim reaches nothing and closes nothing; the jobs stay live.
#[test]
fn inside_the_main_window_the_toolbar_rests_and_the_scrim_takes_every_press() {
    let stub = StubSheet::new(3, &std::rc::Rc::default());
    let size = egui::vec2(1440.0, 900.0);
    let mut harness = inside_bench(OperatingSystem::Nix, size, Builtin::Dark, Box::new(stub));
    let guides = harness.get_by_role_and_label(Role::Button, "Guides");
    assert!(!guides.accesskit_node().is_disabled());
    guides.click();
    harness.run();
    assert!(!harness.state().shell.guides);
    let (commands, pressed) = (
        harness.state().commands.len(),
        harness.state().pressed.len(),
    );
    // In the margin at the window's left, over the Browser, and at its bottom right,
    // over the Tools panel.
    for at in [egui::pos2(8.0, 450.0), egui::pos2(1432.0, 892.0)] {
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(
            &mut harness,
            [egui::Event::PointerMoved(at), press(true), press(false)],
        );
        harness.run();
    }
    assert!(
        harness.state().shell.inside.is_some(),
        "a press closes nothing"
    );
    assert_eq!(harness.state().commands.len(), commands);
    assert_eq!(harness.state().pressed.len(), pressed);
    let tab = harness.state().shell.panel_tab;
    for (modifiers, key) in [
        (Modifiers::NONE, Key::G),
        (Modifiers::COMMAND, Key::Num1),
        (Modifiers::COMMAND, Key::E),
        (Modifiers::COMMAND, Key::I),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run();
    }
    assert!(!harness.state().shell.guides);
    assert_eq!(harness.state().shell.panel_tab, tab);
    let pressed = &harness.state().pressed;
    assert!(!pressed.contains(&ActionId::EXPORT), "{pressed:?}");
    assert!(!pressed.contains(&ActionId::IMPORT), "{pressed:?}");
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::J);
    harness.run();
    assert!(harness.state().pressed.contains(&ActionId::SHOW_JOBS));
    let state = harness.state().state(&harness.ctx);
    assert!(state.dialog && state.modal && state.dialog_window);
    assert!(
        harness.state().host.0.borrow().dialog.is_none(),
        "nothing hosted"
    );
}

/// Decision 114: under Import inside the main window what the scrim covers, the Tools
/// panel here, is hidden from screen readers, the Toolbar staying; closed, it is back.
#[test]
fn inside_the_main_window_what_the_scrim_covers_is_hidden_from_screen_readers() {
    let hidden = |harness: &Harness<'static, Bench>, role, label| {
        let node = harness.get_by_role_and_label(role, label);
        let mut at = Some(node.accesskit_node());
        while let Some(node) = at {
            if node.is_hidden() {
                return true;
            }
            at = node.parent();
        }
        false
    };
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    assert!(!hidden(&harness, Role::Slider, "Brightness"));
    let stub = StubSheet::new(3, &std::rc::Rc::default());
    let size = egui::vec2(1200.0, 600.0);
    let mut harness = inside_bench(OperatingSystem::Nix, size, Builtin::Dark, Box::new(stub));
    assert!(hidden(&harness, Role::Slider, "Brightness"));
    assert!(!hidden(&harness, Role::Button, "Guides"));
    assert!(!hidden(&harness, Role::Region, "Import, CARD"));
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.inside.is_none());
    assert!(!hidden(&harness, Role::Slider, "Brightness"));
}

/// Decision 114: from the start window Import opens in its own window whatever
/// `import.window` says, the start window having no room for it inside.
#[test]
fn from_the_start_window_import_opens_in_its_window_whatever_the_setting() {
    let settings = Settings {
        import_opens: components::ImportWindow::Inside,
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Nix, &settings);
    harness.state_mut().start_shown = true;
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::I);
    harness.run();
    harness.run();
    assert!(harness.state().shell.inside.is_none());
    let hosted = harness.state().host.0.borrow();
    assert_eq!(hosted.dialog.as_ref().map(|d| d.id()), Some("import"));
}

/// Import opens with the recent folders, Open Recent's list, for its Folder's ⌄: newest
/// first, one a check found gone disabled.
#[test]
fn import_opens_with_the_recent_folders_in_folder_s_menu() {
    let settings = Settings {
        import_opens: components::ImportWindow::Inside,
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Nix, &settings);
    let (porto, faro) = ("/Volumes/NAS/2026-09 Porto", "/Volumes/NAS/2026-07 Faro");
    let recents = &mut harness.state_mut().shell.recents;
    recents.opened_at(recents::OpenKind::Folder, PathBuf::from(faro), 1);
    recents.opened_at(recents::OpenKind::Folder, PathBuf::from(porto), 2);
    recents.mark(recents::OpenKind::Folder, Path::new(faro), false);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::I);
    harness.run();
    harness.run();
    assert!(harness.state().shell.inside.is_some(), "opened inside");
    harness
        .get_by_role_and_label(Role::Button, "Folder’s choices")
        .click();
    harness.run();
    let [porto, faro] = ["2026-09 Porto", "2026-07 Faro"].map(|folder| {
        format!("{folder}, /Volumes/NAS, into an existing folder, empties Subfolder")
    });
    let porto = harness.get_by_role_and_label(Role::MenuItemRadio, &porto);
    let faro = harness.get_by_role_and_label(Role::MenuItemRadio, &faro);
    assert!(!porto.accesskit_node().is_disabled());
    assert!(faro.accesskit_node().is_disabled());
    assert!(porto.rect().top() < faro.rect().top());
}

/// Decision 114: Close's keys close Import inside the main window as Close Window does,
/// whatever the platform's binding: Cmd+W on the Mac, Close Window's own, and Ctrl+W on
/// Windows and Linux, Close's, which rests there; the main window stays.
#[test]
fn cmd_w_and_ctrl_w_close_import_inside_the_main_window() {
    use apertrust_engine::session::LibraryCommand;
    let size = egui::vec2(1440.0, 900.0);
    for (os, modifiers) in [
        (OperatingSystem::Mac, Modifiers::MAC_CMD),
        (OperatingSystem::Windows, Modifiers::CTRL),
        (OperatingSystem::Nix, Modifiers::CTRL),
    ] {
        let mut harness = inside_bench(os, size, Builtin::Dark, Box::new(eos_digital()));
        harness.key_press_modifiers(modifiers, Key::W);
        harness.run();
        assert!(harness.state().shell.inside.is_none(), "{os:?}");
        assert!(!harness.state().shell.leaving, "{os:?}");
        let sent = harness.state().task_sent.borrow().clone();
        let cancel =
            |c: &&Command| matches!(c, Command::Library(LibraryCommand::CancelListing { .. }));
        assert_eq!(sent.iter().filter(cancel).count(), 1, "{os:?}");
    }
}

/// Decision 114: inside the main window the Toolbar's » and the cursors' well open
/// nothing, a press on either taking no effect; at rest they open their menus.
#[test]
fn inside_the_main_window_the_toolbar_s_menus_open_nothing() {
    let size = egui::vec2(640.0, 600.0);
    let menus = |harness: &Harness<'static, Bench>| harness.query_all_by_role(Role::Menu).count();
    let press = |harness: &mut Harness<'static, Bench>, name: &str| {
        harness.get_by_role_and_label(Role::Button, name).click();
        harness.run();
    };
    for name in ["More actions", "Pick cursors"] {
        let settings = Settings::default();
        let mut harness = bench_in(OperatingSystem::Nix, &settings, size, Theme::default(), 1.0);
        harness.run();
        press(&mut harness, name);
        assert_eq!(menus(&harness), 1, "{name} at rest");
        let stub = StubSheet::new(3, &std::rc::Rc::default());
        let mut harness = inside_bench(OperatingSystem::Nix, size, Builtin::Dark, Box::new(stub));
        press(&mut harness, name);
        assert_eq!(menus(&harness), 0, "{name} inside");
        assert!(harness.state().shell.inside.is_some(), "{name}");
        let node = harness.get_by_role_and_label(Role::Button, name);
        assert!(!node.accesskit_node().is_disabled(), "{name} never greyed");
    }
}

/// Decision 114: inside the main window, exactly the actions a focused task window
/// leaves stay available: the jobs and the log windows, leaving, Close Window, which
/// closes it, and the interface's size.
#[test]
fn inside_the_main_window_exactly_a_task_window_s_actions_stay_available() {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    let ctx = egui::Context::default();
    let stub = StubSheet::new(3, &std::rc::Rc::default());
    shell.open_inside(
        Box::new(stub),
        recording(&std::rc::Rc::default()),
        true,
        &ctx,
    );
    let flags = shell.state(&ctx, true, true);
    assert!(flags.dialog && flags.modal && flags.dialog_window);
    let inside = State {
        dialog: flags.dialog,
        modal: flags.modal,
        dialog_window: flags.dialog_window,
        ..crate::testing::actions::everything()
    };
    let shown = dialog_host::Shown {
        form: dialog_host::Form::Modal,
        focused: true,
    };
    let window = with_dialogs(crate::testing::actions::everything(), false, Some(shown));
    let available = |state: &State| -> BTreeSet<&str> {
        (actions::all())
            .filter(|action| action.enabled(state))
            .map(|action| action.id.0)
            .collect()
    };
    assert_eq!(available(&inside), available(&window));
    assert!(available(&inside).contains(ActionId::CLOSE_WINDOW.0));
}

/// Decision 114: Close Window closes Import inside the main window, the main window
/// staying, and Quit closes it and leaves, through the app's way out; under an alert the
/// host draws, Close Window and the window's close button leave both the alert and it.
#[test]
fn close_window_closes_import_inside_first_but_never_under_an_alert() {
    let opened = |host: FakeHost| {
        let mut harness = dialogged(host);
        harness.run();
        let ctx = harness.ctx.clone();
        let sent = std::rc::Rc::default();
        let send = recording(&sent);
        let shell = &mut harness.state_mut().shell;
        shell.open_inside(Box::new(eos_digital()), send, true, &ctx);
        (harness, sent)
    };
    let cancelled = |sent: &std::rc::Rc<std::cell::RefCell<Vec<Command>>>| {
        let sent = sent.borrow();
        let cancel = |c: &&Command| {
            matches!(
                c,
                Command::Library(apertrust_engine::session::LibraryCommand::CancelListing { .. })
            )
        };
        sent.iter().filter(cancel).count()
    };
    let (mut harness, sent) = opened(FakeHost::on(OperatingSystem::Mac));
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    assert!(harness.state().shell.inside.is_none());
    assert!(!closing(&harness), "the main window stays");
    assert_eq!(cancelled(&sent), 1);
    let (mut harness, sent) = opened(FakeHost::on(OperatingSystem::Mac));
    press_action(&mut harness, ActionId::QUIT);
    assert!(harness.state().shell.inside.is_none());
    assert!(closing(&harness), "Quit leaves");
    assert_eq!(cancelled(&sent), 1);
    // Under an alert the host draws, Quit's here.
    let host = with_drawn_alerts();
    let (mut harness, sent) = opened(host.clone());
    start_export(&mut harness);
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 1);
    for focused in [true, false] {
        host.0.borrow_mut().alert.as_mut().expect("up").focused = focused;
        press_action(&mut harness, ActionId::CLOSE_WINDOW);
        harness.step();
        assert!(host.0.borrow().alert.is_some(), "still up");
        assert!(harness.state().shell.inside.is_some(), "it stays");
        assert!(!closing(&harness));
    }
    let mut input = egui::RawInput::default();
    let viewport = input.viewports.entry(input.viewport_id).or_default();
    viewport.events.push(egui::ViewportEvent::Close);
    let held = harness.state().dialogs.shown().is_some_and(|s| s.modal());
    assert!(held, "as `raw_input_hook` reads it");
    let ctx = harness.ctx.clone();
    close_inside_first(&mut harness.state_mut().shell, &mut input, held, &ctx);
    assert!(harness.state().shell.inside.is_some());
    assert!(
        input.viewport().close_requested(),
        "the close stays for the alert"
    );
    assert_eq!(cancelled(&sent), 0);
}

/// Decision 114: a job Import inside the main window starts is noted in the frame it is
/// asked, so its `Added` finds it the app's own; and the Mac's modeless Settings closes
/// as Import opens inside.
#[test]
fn import_inside_notes_its_job_as_asked_and_closes_the_mac_s_settings_first() {
    let size = egui::vec2(1440.0, 900.0);
    let mut stub = StubSheet::new(3, &std::rc::Rc::default());
    stub.started = Some(7);
    let harness = inside_bench(OperatingSystem::Nix, size, Builtin::Dark, Box::new(stub));
    assert_eq!(harness.state().mirror.jobs.running().waiting, 1);
    assert!(harness.state().shell.landed.contains_key(&7));
    let settings = Settings {
        import_opens: components::ImportWindow::Inside,
        ..Settings::default()
    };
    let mac = OperatingSystem::Mac;
    let mut harness = bench_in(mac, &settings, size, Theme::default(), 1.0);
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().state(&ctx);
    harness
        .state_mut()
        .shell
        .run(ActionId::SETTINGS, &state, &ctx, &[]);
    harness.run();
    let form = harness.state().host.0.borrow().shown.map(|s| s.form);
    assert_eq!(form, Some(dialog_host::Form::Modeless));
    let stub = StubSheet::new(3, &std::rc::Rc::default());
    harness.state_mut().shell.task = Some(Box::new(stub));
    harness.run();
    assert!(
        harness.state().host.0.borrow().closing,
        "Settings closed first"
    );
    assert!(harness.state().shell.inside.is_some());
    // Settings gone a frame later gives no focus back to its opener under Import: the
    // dialogs' frame told so, as `take_dialogs` tells it while a task is inside.
    let host = FakeHost::on(mac);
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    let opener = egui::Id::unique("Settings' opener");
    for (give_back, focused) in [(false, None), (true, Some(opener))] {
        host.0.borrow_mut().closed = Some(dialog_host::Closed {
            opener: Some(opener),
        });
        dialogs.frame(&ctx, give_back);
        assert_eq!(ctx.memory(|m| m.focused()), focused, "{give_back}");
    }
}
