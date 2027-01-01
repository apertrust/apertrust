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

//! An operation whose setup work a plan on the engine thread leaves to a job (decision
//! 179), for the tests of the session and of its clients that wait for the exact frame.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use apertrust_plugin::{
    Domain, ImageContext, ImageDesc, Kernel, Manifest, Operation, PrepareError, Prepared, Schema,
    SetupWork, Slot, Stage,
};

/// The key of [`Deferring`]'s one setup work.
pub const KEY: &[u8] = b"deferring";

static MANIFEST: Manifest = Manifest {
    id: "deferring",
    version: 1,
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 99.6,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: true,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: None,
    notes: &[],
};

static SCHEMA: Schema = Schema {
    version: 1,
    params: &[],
};

static KERNEL: Kernel = Kernel {
    name: "deferring",
    wgsl: "",
    derivatives: false,
};

/// How far its setup has gone, and what its calls did.
#[derive(Debug, Default)]
struct State {
    /// Whether the work is done and kept.
    kept: bool,
    /// Whether `run_setup` waits for [`Deferring::hold`]'s hold to be let go.
    held: bool,
    /// How long `run_setup` takes once let go.
    delay: Duration,
    /// How many times `run_setup` ran the work.
    runs: u32,
    /// How many `prepare`s left it out.
    deferred: u32,
    /// How many `prepare`s did it themselves.
    inline: u32,
}

/// An operation on in every edit that runs no pass, so the plan leaves it out, and whose
/// `prepare`, until its setup work is done, leaves it out where
/// `ImageContext::defer_setup` is set, one [`SetupWork`] of [`KEY`], and does it where it
/// is not. `run_setup` does it, once [`Deferring::hold`]'s hold is let go. Each test makes its
/// own ([`Deferring::new`]), since what it keeps is its own.
#[derive(Debug, Default)]
pub struct Deferring {
    state: Mutex<State>,
    changed: Condvar,
}

impl Deferring {
    /// One for the test's run, its setup not done.
    pub fn new() -> &'static Deferring {
        Box::leak(Box::default())
    }

    /// `operations` with this one.
    pub fn among(
        &'static self,
        operations: &[&'static dyn Operation],
    ) -> &'static [&'static dyn Operation] {
        let mut operations = operations.to_vec();
        operations.push(self);
        Box::leak(operations.into_boxed_slice())
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `run_setup` waits from now until what this returns is released or dropped, so a test
    /// that fails before it lets go never leaves a job waiting for ever, which the session's
    /// end would wait for: held after the session in the test's bindings, it drops first.
    pub fn hold(&'static self) -> Holding {
        self.lock().held = true;
        Holding(self)
    }

    fn let_go(&self) {
        self.lock().held = false;
        self.changed.notify_all();
    }

    /// `run_setup` takes `delay`, once let go.
    pub fn taking(&self, delay: Duration) {
        self.lock().delay = delay;
    }

    /// How many times `run_setup` ran the work.
    pub fn runs(&self) -> u32 {
        self.lock().runs
    }

    /// How many `prepare`s left the work out.
    pub fn deferred(&self) -> u32 {
        self.lock().deferred
    }

    /// How many `prepare`s did the work themselves.
    pub fn inline(&self) -> u32 {
        self.lock().inline
    }
}

/// [`Deferring::hold`]'s hold on its `run_setup`, let go as it drops.
#[derive(Debug)]
pub struct Holding(&'static Deferring);

impl Holding {
    /// Lets `run_setup` go on.
    pub fn release(self) {}
}

impl Drop for Holding {
    fn drop(&mut self) {
        self.0.let_go();
    }
}

impl Operation for Deferring {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    fn prepare(
        &self,
        _: &apertrust_plugin::ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let mut prepared = Prepared::per_pixel(input, Vec::new(), Vec::new());
        prepared.passes.clear();
        let mut state = self.lock();
        if state.kept {
            return Ok(prepared);
        }
        if image.defer_setup {
            state.deferred += 1;
            prepared.deferred.push(SetupWork { key: KEY.to_vec() });
        } else {
            state.inline += 1;
            state.kept = true;
        }
        Ok(prepared)
    }

    fn run_setup(&self, work: &SetupWork) {
        assert_eq!(work.key, KEY);
        let mut state = self.lock();
        while state.held {
            state = (self.changed.wait(state)).unwrap_or_else(PoisonError::into_inner);
        }
        let delay = state.delay;
        drop(state);
        std::thread::sleep(delay);
        let mut state = self.lock();
        state.runs += 1;
        state.kept = true;
    }
}
