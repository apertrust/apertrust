# 0145. A lost graphics device ends the session's work cleanly

## Context

The window and the engine share one wgpu device (decision 17). When the driver resets the GPU, as amdgpu's ring timeout does, or the card or its driver goes away, wgpu marks the device lost. From then on every `Device::poll` panics ("Parent device is lost"), on the engine thread outside the turn's panic guard where the jobs' tasks are stepped, and the window's renderer fails on the same device. The edit, which no GPU holds, was safe, but the app ended with panics.

## Decision

**A lost device is an error, never a panic.** `GpuContext` records the device's loss as the driver reports it (`Device::set_device_lost_callback`), for the context and every clone of it, and every poll of the engine's goes through `GpuContext::poll`, which answers `ComputeError::DeviceLost` for a lost device where wgpu's own poll panics, a panic of the poll that finds the loss included. A wait for submitted work returns the same error, and a task whose work will never finish is dropped, so its job fails at its next step.

**The session says so once and goes on refusing.** The first turn that finds the device lost:

- saves the open photo's edit, as a close does, with no thumbnail drawn;
- closes the photo and tells it once, `SessionError::DeviceLost(reason)`, with the view, the picker and the selection told as after a panic;
- hands the photos a batch's job brings meanwhile to the edit writer, so the job goes on to its end;
- and refuses each command of that turn and of every turn after, `Refused { command, error: DeviceLost }`, which changed nothing, since nothing more computes or draws on the device.

The app takes `DeviceLost` as it takes `Panicked`: the photo's open ends and the Settings › Storage clears stop waiting; the jobs it shows are not ended as failed, since the engine goes on and each ends by its own event, a GPU job failing through its step.

## Options considered

- **Catching the panic:** wgpu's panic leaves the thread's state half done, and every turn after would panic again.
- **Opening the device again at once:** the window's device is eframe's, which cannot take another; the engine alone could, with the window still on the lost one.
- **Ending the session as `Stopped`:** it loses the reason, and the edit's save would depend on the thread's end.

## Consequences

- The window's own loss, the renderer's panic in egui-wgpu, and a message and a restart for the person, are the app's: planned, one issue of their own.
- A test destroys a device and polls it once, wgpu then reporting it lost with the reason Destroyed; the driver's reset reports it as the first failing call does.
