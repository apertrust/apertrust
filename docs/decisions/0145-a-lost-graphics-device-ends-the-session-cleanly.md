# 0145. A lost graphics device ends the session's work cleanly

## Context

The window and the engine share one wgpu device (decision 17). When the driver resets the GPU, as amdgpu's ring timeout does, or the card or its driver goes away, wgpu marks the device lost. From then on every `Device::poll` panics ("Parent device is lost"), on the engine thread outside the turn's panic guard where the jobs' tasks are stepped, and the window's renderer fails on the same device. The edit, which no GPU holds, was safe, but the app ended with panics.

## Decision

**A lost device is an error, never a panic.** `GpuContext` records the device's loss as the driver reports it (`Device::set_device_lost_callback`), for the context and every clone of it. Every poll of the engine's goes through `GpuContext::poll`. For a lost device it answers `ComputeError::DeviceLost`, where wgpu's own poll panics, a panic of the poll that finds the loss included. A wait for submitted work returns the same error. A task whose work will never finish is dropped, so its job fails at its next step.

**The session says so once and goes on refusing.** The first turn that finds the device lost:

- saves the open photo's edit, as a close does, with no thumbnail drawn;
- closes the photo and tells it once, `SessionError::DeviceLost(reason)`, with the view, the picker and the selection told as after a panic;
- sets the flag its handle reads, `Session::loss_saved`, once the edit's write is done, for a client that ends without reading the events;
- hands the photos a batch's job brings meanwhile to the edit writer, so the job goes on to its end;
- and refuses each command of that turn and of every turn after, `Refused { command, error: DeviceLost }`, which changed nothing, since nothing more computes or draws on the device.

The mirror takes `DeviceLost` as it takes `Panicked`: the photo's open ends and the Settings › Storage clears stop waiting. The jobs it shows are not ended as failed, since the engine goes on and each ends by its own event, a GPU job failing through its step.

**The app says so and ends, never a panic.** The window draws on the same device, so once it is lost nothing the window draws can show, and egui-wgpu's renderer panics on it. The app checks `GpuContext::lost` at the top of each frame, before anything is drawn on the device, and where it is lost:

- writes what Quit writes without anything that needs the GPU: the window's place and the settings, and the exit's own writes;
- wakes the session, which saves an unsaved edit only inside a turn and, idle, blocks until a command comes, so a loss the window found first would otherwise save nothing: it sends `FreeMemory`, which changes nothing, and its turn, the device being lost, saves the edit and tells `DeviceLost`. The app waits for that word and for the edit's write, bounded at two seconds;
- shows the person the system's own alert, which asks no GPU, after that wait: "The graphics card stopped", saying the edits are saved, or, where the save could not be confirmed in the two seconds (the session did not answer, a write failed or it refused a change for the loss, the open photo's or that of a photo left, or a Metadata field's draft was never sent), that the last change may not be saved; and that Apertrust must be opened again, with the driver's reason as a detail line, in the app's language, its one button Close;
- ends the process with status 3, never a panic, a signal or a crash report. The next start says nothing, as after Quit: the alert has already said whether the edit was saved.

`lost::Ending::end` is the one function that does it, called from three places: the frame's check; the panic hook, for a loss that lands between that check and the window's paint, where a panic of the main thread while the device is lost is the same end; and the session's own `SessionError::DeviceLost`, should it arrive first. The message is asked once, and a frame after the end draws nothing. A panic while the end is under way, of any other thread, or with the device whole, goes on as before.

Both ends run with the submit gate free (`Ending::released`). The window holds the gate through each of its callbacks, and the session's turn under way may be waiting for it to submit before the turn that saves the edit. Holding it through the wait would leave that save undone.

**The panic's end waits for the save too.** The panicking thread may hold the window's locks and can no longer drain the session's events, so it uses only what takes no lock it may hold:

- it wakes the session with `FreeMemory` through a `Sender` of its own, whose lock nothing panics under;
- it waits, bounded at the same two seconds, for `Session::loss_saved`, an atomic flag;
- like the frame's end, it frees the submit gate while it waits and ends.

A session that never answers is not waited on past the bound. The panic's end leaves out the exit's writes, which a panic leaves nothing to write with, and always uses the "may not be saved" wording: whether the write failed, or a change was refused for the loss, reaches only the mirror.

## Options considered

- **Catching the panic:** wgpu's panic leaves the thread's state half done, and every turn after would panic again.
- **Opening the device again at once:** the window's device is eframe's, which cannot take another; the engine alone could, with the window still on the lost one.
- **Ending the session as `Stopped`:** it loses the reason, and the edit's save would depend on the thread's end.
- **A message drawn in the window:** the device that draws it is the one that is lost.
- **Restarting the app by itself:** the card that was reset may be reset again, and a person reading the message is not told why the window went.

## Consequences

- The alert is the system's: rfd's message dialog on the Mac, Windows and Linux, where decision 41's alerts, drawn in the window, cannot be. Its title and text are logged first, so they reach the log wherever the alert shows nothing. On the Mac, with no parent window, it is `CFUserNotificationDisplayAlert`, with the button's own label. On Windows rfd is built without `common-controls-v6`, so it is `MessageBoxW`, and its button is the system's own OK, in the system's language: the one place decision 41's rule that a button never takes the system's own OK does not hold, since the task dialog that would keep the label needs a manifest and a feature this one dialog does not justify. On Linux it is zenity's, which rfd runs with `--no-markup`, so the words show as they are, and which shows nothing where zenity is missing. Android has no such alert, and says it in the log alone.
- A debug build with `APERTRUST_LOSE_DEVICE=SECONDS` destroys the window's device that long after it opens, for a hand check of the message.
- A test destroys a device and polls it once, wgpu then reporting it lost with the reason Destroyed; the driver's reset reports it as the first failing call does.
