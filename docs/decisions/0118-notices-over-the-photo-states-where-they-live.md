# 0118. Notices over the photo, states where they live

## Context

The app tells the person what happened in several ad-hoc ways, each written for its own case:

- **Words in the photo's middle** (`viewer_words`): one plate joining a failed save of the photo left, the mirror's `notice` (another program's change that kept no move of the history, `SessionError::MoveNotKept`), a failed command or render, and the shell's `status`. Two of them last until another photo is asked for, covering the photo while the person edits, with no way to close them.
- **The shell's `status`:** a style created, an edit copied, and a style not deleted, renamed or copied, each gone after 5 s, so a failure vanishes unread.
- **A batch's notice** with its Undo at the photo's foot, above the caption, for 5 s of wall time, so it can run out under a task or while the window is minimised.
- **Rendering…** in the viewer bar.

Still to come, each needing a place: the echo of a change a shortcut makes, darktable's toast ([0098](0098-actions-and-shortcuts-after-darktable.md)), the library's notices (`Event::Notice`, [0059](0059-one-event-system.md)), and the zoomed view shown enlarged (decision 116).

darktable sends all of it through one overlay: its log, two messages at the centre view's foot for 5 s plus 1 s per 40 characters, and its toast, at the top for 1.5 s. Its users find it in the way of the photo, too long for an echo of a key and too short for a problem. What shows where, for how long, and through what API?

## Decision

**Four kinds. Events show over the photo; states are drawn where they live; problems stay.** One API, `Notice`, carries the three kinds that are events; a state is never a notice. Planned throughout, built in the steps below.

| Kind | What it is | Where | How long | Screen readers |
| --- | --- | --- | --- | --- |
| Echo | The feedback of a change made away from its control: "Exposure: +1.20 EV", "Shift+E not assigned" | The top lane: centred on the photo, 12 points below the photo area's top edge; one at a time, the newest replacing the last; no ✕ | 1.5 s after the last change, darktable's `DT_CTL_TOAST_TIMEOUT` | Polite, once the value has rested 500 ms |
| Result | Something that ended: "Warm film applied to 12 photos · Undo", "Edit copied: 5 tools", an export's end, a library notice | The bottom lane: centred on the photo, its bottom 12 points above the photo area's bottom edge, never its centre; at most two plates, problems first | 5 s plus 1 s per 40 characters, darktable's log, counted only while it can be seen; the setting Messages stay | Polite |
| Problem | Something gone wrong that needs the person: "Not saved: the disk is full", "Style not deleted: …", a command or render that failed | The bottom lane, with the warning sign and ✕ | Until closed or resolved: never timed out, never pushed out, waiting in order where the lane is full | Assertive, once |
| State | Something true for a while: the edit not saved, Rendering…, viewing only, the zoomed view shown enlarged | Drawn by its owner on what it qualifies | While it is true | Its owner's own name and description |

**Echoes.**

- **Shown only while the changed control is out of sight:** its tool collapsed or hidden, scrolled out of the Tools panel, or in another tab. A change whose control is in sight shows nothing over the photo. A deliberate departure from darktable, whose toast echoes every change.
- **A key with nothing on it** ("Shift+E not assigned") always shows, having no control to look at.
- **Screen readers hear an echo** whenever the change was made away from the control, in sight or not, once its value has rested 500 ms, the final words only.
- **Worded by the action dispatcher** (decision 98) from the control's definition, its name and its value as the row writes it, in tabular figures so a changing value does not jitter. A tool's author writes nothing for them.

**Results.**

- **The bottom lane shows at most two plates,** the newest nearest the photo's edge, so it never grows past two plates' height.
  - **Problems come first,** oldest first. Problems beyond the room wait in order, never dropped. The upper plate then ends in "+N more", the count of notices waiting, in its words and its name for screen readers. The next is shown as one is closed or withdrawn. A keyed problem replaces its own, so a repeat never adds one.
  - **Results take the room problems leave.** The queue holds at most two results: a third pushes the oldest out early. A result with no room waits, its clock stopped, since it cannot be seen.
- **The clock counts only while the notice can be seen:**
  - the main window is shown, not minimised and focused;
  - nothing of the app is over the Viewer (a task or sheet inside the window, a modal's scrim);
  - the lanes are not held back (below).

  It pauses while the pointer or the keyboard focus is on the notice, and the rest of its time runs once they leave.
- **✕ closes it,** and Esc closes the notice that has the keyboard focus. Esc is never a global dismiss: it also ends a picker ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)).
- **Every action on a notice has a second way,** so no time limit stands between a person and it: Show in Finder is the jobs window's row; Try Again is the save state's alert. A batch's Undo (`UndoBatch`) targets its batch. Its second way, Ctrl+Z and Edit › Undo, takes back that batch only while it is the latest change on the active photo, one of the batch's photos ([0109](0109-a-style-on-every-selected-photo-one-batch-one-undo.md)). After another change there, or with a photo outside the batch active, Ctrl+Z undoes that change instead. Messages stay's Until closed is what keeps the batch's Undo in reach.
- **Messages stay,** a setting in Settings › General's Interface group, `notices.stay`, a choice of `standard` (the default), `longer` and `until_closed`. Longer doubles a result's time; Until closed removes the timer, so a result stays until it is closed or a newer result pushes it out, the lane still holding two. Echoes keep their 1.5 s, and problems stay whatever it says.

**Problems.**

- **A problem stays** until the person closes it or its owner withdraws it as resolved. It is never timed out, and never pushed out of the lane.
- **Its owner's own warning stays too.** Not saved is the Toolbar's save state, in its slot after the cursors' well and the jobs spinner. It is the warning sign and Not saved in `warning`, with no plate at rest. Its tooltip says why, and its click opens the alert with Try Again as built. The notice "Not saved: <reason>" carries Try Again, whose second way is that alert, and the next write that succeeds withdraws it. The save state's live region keeps "Saved" for that success; "Not saved: <reason>" is said once, by the notice.
- **The photo left's failed write** is a problem naming that photo, kept until closed.
- **Nothing in the photo's middle any more.** The Viewer's own words stay centred in its slot only where no photo is drawn: no photo, a photo opening with no picture yet, a photo that could not be opened. A failed render over a last frame is a problem.

**States.** Their owner draws them each frame from its own state, never as a timed message:

- **The zoomed view shown enlarged** (decision 116): a warning on the zoom's value, "⚠ 100%", the sign in `warning` before the scale, its reason in the button's tooltip and description.
- **Rendering…** moves from the viewer bar to the caption: a quiet word in `text_secondary` after the file name and its marks, after the same second.
- **Viewing only,** as the caption says it today.
- **Not saved,** the Toolbar's save state, above.

**The viewer bar holds situational controls, no status:** beside its photo toggles, the layer menu, the values under the cursor and the zoom, only what a situation brings, a picker's words now and mask controls later.

**Holding back while the person judges.** The notices over the photo fade out and their clocks stop in three cases:

- while a slider is dragged;
- while a drag on the photo is under way (a pan, a picker's area, later a brush);
- while before and after are compared.

A problem shrinks meanwhile to the warning sign alone, 16 points, where its plate stood. All come back as the gesture ends.

**No message history.** No Activity window, no log button, no unread dot: a closed message is gone. The jobs window stays for jobs, its finished rows the record of what they did.

**Plates.**

- **Solid,** never translucent: `raised`, with `menu_edge`, `menu_shadow` and `popup_radius`, the words in `text`, with `spacing.m` above and below them and `spacing.l` before them, and `spacing.xs` after a button or ✕ at the plate's end. A problem's warning sign in `warning` stands before its words, so its kind shows by shape as well as colour.
- **One line,** at most `notice_width` (480) points and never wider than the photo area less 16 points each side. Words that do not fit are cut at their end, with the action and ✕ kept whole. The full words are in the plate's tooltip and its screen reader's name.
- **The action** is a text button, ✕ an `IconButton` with the Close icon.
- **Motion:** a fade in over `notice_in_ms` (120 ms) and out over `notice_out_ms` (200 ms), no slide; a replaced echo changes its words with no fade; a cut with reduced motion on or the motion tokens at zero.
- **New tokens,** planned: the sizes `notice_width` and `notice_inset` (12), and the motion `notice_in_ms` and `notice_out_ms`. No new colour: the reading times are the setting's, never a theme's.

**Accessibility.**

- Live nodes with `Role::Status`, always in the tree and empty while there is nothing to say: one per lane, and two for the bottom lane, a polite one for results and an assertive one for problems.
- The focus never moves as a notice is posted.
- The bottom lane is a stop of F6's cycle while it shows a result or a problem, Tab reaching its action and its ✕.

**One API.** A notice is plain data, posted from anywhere in the app into one queue in the app's UI state and drawn by one renderer:

```rust
pub struct Notice {
    pub kind: NoticeKind,              // Echo, Result or Problem: its lane, time and politeness
    pub key: NoticeKey,                // a later notice of the same key replaces it in place
    pub message: Message,              // a Fluent id with its arguments, worded as it is drawn
    pub action: Option<NoticeAction>,  // its words, what it runs, and its second way
    pub source: NoticeSource,          // App, Tool(id), Session or Library
    pub photo: Option<PathBuf>,        // the photo it is about
}

pub enum Post {
    Show(Notice),
    Withdraw(NoticeKey), // a problem resolved, or a notice no longer true
}
```

- **The ways in:**
  - The app and its utilities post through one intent, `Intent::Notice(Post)`, a utility through its `Context`, never egui.
  - The mirror returns `Reaction::Notice(Post)` for what the session reports (a batch's end, a failed write and the write after it, a failed command or render, `Event::Notice`).
  - The dispatcher posts echoes.
  - A processing tool runs no interface code: it reaches the person through the session's `Event::Notice` or the dispatcher's echo.
- **The queue,** `Notices` in the app's UI state, posts and withdraws, replaces by key, keeps the lanes' order and limits, and ticks the clocks with whether the lanes can be seen. In debug builds and tests it refuses:
  - an action with no second way, or one naming an action the registry lacks;
  - an echo with an action;
  - a problem with no key.
- **The renderer** is one design-system component, `NoticeLanes`, given the photo area and the worded plates, and reporting Close, Action or Hovered for a plate; it holds no engine or tool type ([0036](0036-the-design-system.md)).
- **The engine's and library's `Event::Notice`** (planned, decision 59) feeds the same queue. It gains `severity`, `Info` or `Problem`, and a `key` beside its message id, arguments and photo. The key is optional for `Info` and required for `Problem`, as the queue requires it. The mirror takes `Info` as a result. How it shows stays each client's: the CLI logs it.
- **States are not notices:** each owner draws its state from the mirror or the app's state, as the save state and the caption do.

**What it replaces:** the mirror's `notice` and the words in the photo's middle (`viewer_words`), but for the Viewer's own words where no photo is drawn; the shell's `status` and its 5 s failures; the batch's notice (`batch_notice`). Decision 98's toasts are echoes, and the library's notices results and problems.

**The steps,** each one pull request usable on its own:

1. **118.1, the queue, the renderer and the bottom lane:**
   - `Notice`, `Post`, `Notices`, `NoticeLanes`, `Intent::Notice` and `Reaction::Notice`.
   - Today's notices moved into it as results and problems, Not saved's notice among them.
   - Clocks counting only while seen; ✕, Esc and the live nodes.
   - The lane's limit tested with six problems posted. There are two plates, the upper ending in "+4 more", and the lane is two plates high. Each problem is reached in turn by the pointer's ✕ and by F6, Tab and Esc. A result posted meanwhile waits with its clock stopped until a plate is free.
2. **118.2, holding back and Messages stay:** the fade during a slider's drag, a drag on the photo and before and after, a problem's small mark; the setting `notices.stay`.
3. **118.3, echoes,** with decision 98's step 4: the top lane and the dispatcher's echoes, shown while the control is out of sight.
4. **118.4, states:** Rendering… to the caption; the zoom value's warning with decision 116.
5. **118.5, `Event::Notice`** from the library and the engine, with `severity` and `key`, with the library's step 12.

## Options considered

- **darktable's log and toast as they are:**
  - everything over the photo;
  - a problem gone after 5 s;
  - an echo for every change;
  - a click anywhere on a message closing it, where a click on the photo belongs to the cursor.
- **Everything over the photo,** states included: Rendering…, viewing only and the enlarged view would cover the photo for as long as they last, or fade while still true.
- **A status bar:** a strip the photo gives up for good, away from where the eyes are, so a change there goes unseen.
- **The viewer bar for status:** status crowds the controls a situation brings, a picker's words now and mask controls later, and one bar would mean two things.
- **A message history window,** an Activity window or darktable's log history with an unread dot: a second place to watch, and a dot people learn to ignore. Problems stay until closed, every action has a second way and jobs keep their rows, so nothing is left that needs a history.
- **An echo always,** as darktable's toast: it covers the photo with what the control in sight already shows.

## Consequences

- The app gains `notices.rs` with `Notice`, `Post` and `Notices`, `Intent::Notice` and `Reaction::Notice`; `apertrust-ui` gains `NoticeLanes` and the four tokens; the settings schema gains `notices.stay`.
- `viewer_words` keeps only the Viewer's own words where no photo is drawn; the mirror's `notice`, the shell's `status` and `batch_notice` go.
- `Event::Notice` gains `severity` and `key` ([events.md](../events.md#notices-for-the-user)).
- [0057](0057-jobs-as-darktables-control-jobs.md)'s jobs window stays for jobs; [0059](0059-one-event-system.md)'s planned `Event::Notice` shows through this queue; [0092](0092-the-toolbar.md)'s guard for a hidden save state keeps the problem notice; [0098](0098-actions-and-shortcuts-after-darktable.md)'s feedback is the echo, its step 4 building step 118.3; decision 116's enlarged view is a warning on the zoom's value.
- [gui.md](../gui.md#notices-and-states) holds the design, [the roadmap](../roadmap.md#the-window-and-the-shell) the steps.
