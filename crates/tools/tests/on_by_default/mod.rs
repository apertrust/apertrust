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

//! What the tools on by default share (decision 115; `docs/tools/README.md`, Rows every
//! table has): their off rows. Off, at its defaults or holding values, the tool renders
//! byte-identical to the default pipeline without its operations, its plan and cache
//! keys too; turned off and on again it renders as
//! before; its reset when off renders as no edit, the tool on. Each such tool's test file
//! includes it with `mod on_by_default;` and calls [`OffRows`] under its own names.

use apertrust_engine::edit::Edit;
use apertrust_engine::pipeline::{Instance, Pipe};
use apertrust_operations::OPERATIONS;
use apertrust_tools::Base;
use apertrust_tools::ProcessingTool;

use crate::common::{self, Bench, Rendered, exact, small_raw};
use crate::corpus::{each_corpus_raw, export_bench};

/// What the off rows read: the frame, colorout's output, every operation the edit plans.
#[derive(Debug, Clone, Copy)]
pub struct Frame;

impl common::Measure for Frame {
    fn keep(self, _: &mut Vec<Instance<'static>>, _: bool) {}
}

/// Edits that leave the tool on by default off: turned off at its defaults, and turned
/// off holding every value [`common::moved`] sets.
pub fn off(tool: &dyn ProcessingTool) -> Vec<Edit> {
    let mut at_defaults = Edit::default();
    at_defaults.enable(tool, false).unwrap();
    let mut holding = common::moved(tool);
    holding.enable(tool, false).unwrap();
    for edit in [&at_defaults, &holding] {
        assert!(!edit.is_on(tool));
    }
    vec![at_defaults, holding]
}

/// The off rows of a tool on by default, as every such tool's table has them.
pub struct OffRows {
    pub tool: &'static dyn ProcessingTool,
    /// The letter the tool's rows are named by, `"E"` for Exposure's.
    pub letter: &'static str,
}

impl OffRows {
    /// The default pipeline on `bench` without the operations the tool owns a parameter
    /// of.
    fn without(&self, bench: &Bench) -> Vec<Instance<'static>> {
        let owned: Vec<&str> = (self.tool.owns().iter())
            .map(|owned| owned.operation)
            .collect();
        let mut instances = bench.instances(&Edit::default(), Frame);
        instances.retain(|instance| !owned.contains(&instance.operation.manifest().id));
        instances
    }

    /// The rows on one pipeline, as the session renders: no edit, the default pipeline
    /// without the tool's operations, each edit off as that; moved, then turned off and on
    /// again, as moved; off holding values, then the tool's reset, as no edit but the
    /// controls its reset keeps (`ProcessingTool::reset_keeps`), on.
    fn holds(&self, bench: &mut Bench) {
        let none = bench.edit(&Edit::default(), Frame);
        for edit in off(self.tool) {
            let without = self.without(bench);
            let without: Rendered = bench.render(&without);
            assert!(
                exact(&without, &bench.edit(&edit, Frame)),
                "{} off on {:?}: {edit:?}",
                self.letter,
                bench.pipe
            );
        }
        let mut edit = common::moved(self.tool);
        let moved = bench.edit(&edit, Frame);
        edit.enable(self.tool, false).unwrap();
        bench.edit(&edit, Frame);
        edit.enable(self.tool, true).unwrap();
        assert!(
            exact(&moved, &bench.edit(&edit, Frame)),
            "{} off and on again on {:?}",
            self.letter,
            bench.pipe
        );
        edit.enable(self.tool, false).unwrap();
        let mut kept = Edit::default();
        let id = self.tool.definition().tool.id;
        for &control in self.tool.reset_keeps() {
            if let Some(value) = edit.tool(id).and_then(|values| values.get(control)) {
                (kept.set_control(
                    self.tool,
                    control,
                    value.clone(),
                    &common::photo(),
                    &Base::new(OPERATIONS, &common::photo()),
                ))
                .unwrap();
            }
        }
        edit.reset_tool(self.tool);
        let held = edit.tool(id).cloned().unwrap_or_default();
        assert!(edit.is_on(self.tool) && held.marks().next().is_none());
        assert!((held.values()).all(|(control, _)| self.tool.reset_keeps().contains(&control)));
        let none = if kept.is_empty() {
            none
        } else {
            bench.edit(&kept, Frame)
        };
        assert!(
            exact(&none, &bench.edit(&edit, Frame)),
            "{} reset when off on {:?}",
            self.letter,
            bench.pipe
        );
    }

    /// The off rows on a small raw through the export and the viewport.
    pub fn off_renders_as_the_default_pipeline_without_its_operations(&self) {
        for pipe in [
            Pipe::Export,
            Pipe::Viewport {
                width: 40,
                height: 30,
            },
        ] {
            let (mosaic, image) = small_raw(-0.67);
            self.holds(&mut Bench::mosaic(&mosaic, image, pipe));
        }
    }

    /// Off on every corpus raw: the tool off, at its defaults or holding values, plans the
    /// very instances and cache keys the default pipeline without its operations does.
    pub fn off_on_the_corpus(&self) {
        let mut raws = 0;
        each_corpus_raw(|name, image, input| {
            let bench = export_bench(image.clone(), input.clone());
            let keys = |instances: &[Instance]| common::keys(instances, &image, &input);
            for edit in off(self.tool) {
                assert_eq!(
                    keys(&bench.instances(&edit, Frame)),
                    keys(&self.without(&bench)),
                    "{} off on {name}",
                    self.letter
                );
            }
            raws += 1;
        });
        println!("{} off holds on {raws} raws", self.letter);
    }
}
