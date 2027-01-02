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

//! What the pipeline logs (`-d pipe`, `-d perf` and `-d memory`): a plan's operations
//! and passes with their parameters, a render's passes with their GPU times, and the
//! memory, each line fitting the log's columns.

use apertrust_plugin::{Kind, ParamValues, Schema, Value};

use super::*;

/// Logs, under `-d memory`, a viewport whose buffers come to more than the budget with
/// the whole-image scratch its operations keep at full resolution (decision 15): one that
/// does not tile, as a viewport over the budget does (decision 14), so that scratch, 40
/// bytes a pixel of the full resolution for haze removal, is held beside demosaic's
/// full-resolution image, counted in the plan's bytes, as an export holds its rounds'.
pub(super) fn log_full_resolution(plan: &Plan, limits: &Limits) {
    let full: Vec<&PlannedOperation> = plan
        .operations
        .iter()
        .filter(|op| op.full_resolution.is_some())
        .collect();
    let held: u64 = full
        .iter()
        .flat_map(|op| &op.scratch)
        .map(|&index| plan.scratch[index])
        .sum();
    if held > 0 && plan.bytes() > limits.budget {
        let ids: Vec<&str> = full.iter().map(|op| op.id).collect();
        tracing::debug!(
            target: "memory",
            "viewport: {:.0} MiB of buffers, {:.0} MiB of them whole-image scratch at full resolution for {}, over the {:.0} MiB budget",
            mebibytes(plan.bytes()),
            mebibytes(held),
            ids.join(", "),
            mebibytes(limits.budget)
        );
    }
}

/// Logs a plan: what it renders, at debug level, or at trace for an export's tile, whose
/// tiles the export sums up; then `lines`, each operation's, at trace.
pub(super) fn log(plan: &Plan, lines: &[String]) {
    let pipe = match plan.pipe {
        Pipe::Export => "export".to_owned(),
        Pipe::Resampled(Resample {
            output: [width, height],
            ..
        }) => format!("export at {width}×{height}"),
        Pipe::Viewport { .. } => "viewport".to_owned(),
        Pipe::Tile {
            region: [x, y, width, height],
            ..
        } => format!("tile {width}×{height} at {x},{y}"),
        Pipe::Detail {
            region: [x, y, width, height],
            scale,
        } => format!("detail {width}×{height} at {x},{y}, scale {scale}"),
    };
    // A viewport's tiles run their operations once a tile.
    let mut ids: Vec<&str> = plan.operations.iter().map(|op| op.id).collect();
    ids.sort_unstable();
    ids.dedup();
    let passes = plan.operations.iter().map(|op| op.passes.len()).sum();
    let (_, output) = plan.output();
    let summary = format!(
        "plan: {pipe}, {}, {}, {output}",
        count(ids.len(), "op", "ops"),
        count(passes, "pass", "passes")
    );
    if matches!(plan.pipe, Pipe::Tile { .. }) {
        tracing::trace!(target: "pipe", "{summary}");
    } else {
        tracing::debug!(target: "pipe", "{summary}");
    }
    for line in lines {
        tracing::trace!(target: "pipe", "{line}");
    }
}

/// The characters a log line's message takes after its time and domain, so the line
/// fits `apertrust_base::log`'s 100 columns.
pub(super) const MESSAGE: usize = 80;

/// `items` after `head`, comma-separated, in as many lines of at most [`MESSAGE`]
/// characters as they need, each starting with `head`.
pub(super) fn pack(head: &str, items: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for item in items {
        if !line.is_empty() && line.chars().count() + 2 + item.chars().count() > MESSAGE {
            lines.push(std::mem::take(&mut line));
        }
        if line.is_empty() {
            line = format!("{head} {item}");
        } else {
            line.push_str(", ");
            line.push_str(item);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// "1 pass", "3 passes".
pub(super) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The perf domain's detail for a render: each pass's GPU time, `passes` in dispatch
/// order beside the operation each belongs to, `operations`. A pass named after an entry
/// point of its operation's kernel is named after the operation too, `pass demosaic
/// rcd_step_1: 2.1 ms`, so the lines add up by operation as darktable's `-d perf` lists
/// its modules; a pass that runs once a viewport tile is added up, `(20×)`.
pub(super) fn pass_lines(passes: &[(&str, f64)], operations: &[&str]) -> Vec<String> {
    let mut totals: Vec<(&str, &str, f64, usize)> = Vec::new();
    for (&(name, ms), &operation) in passes.iter().zip(operations) {
        match totals
            .iter_mut()
            .find(|(op, pass, ..)| (*op, *pass) == (operation, name))
        {
            Some((.., total, runs)) => {
                *total += ms;
                *runs += 1;
            }
            None => totals.push((operation, name, ms, 1)),
        }
    }
    totals
        .into_iter()
        .map(|(operation, name, ms, runs)| {
            let pass = if name == operation {
                name.to_owned()
            } else {
                format!("{operation} {name}")
            };
            match runs {
                1 => format!("pass {pass}: {ms:.1} ms"),
                _ => format!("pass {pass}: {ms:.1} ms ({runs}×)"),
            }
        })
        .collect()
}

/// Parameter values as `name value` pairs, choices by name.
pub(super) fn describe(schema: &Schema, values: &ParamValues) -> Vec<String> {
    schema
        .params
        .iter()
        .filter_map(|param| {
            let value = values.get(param.name)?;
            Some(match (param.kind, value) {
                (Kind::Choice { choices, .. }, Value::Choice(index)) => {
                    format!(
                        "{} {}",
                        param.name,
                        choices.get(index as usize).unwrap_or(&"?")
                    )
                }
                (_, value) => format!("{} {value}", param.name),
            })
        })
        .collect()
}

/// Mebibytes, for the memory domain.
pub(crate) fn mebibytes(bytes: u64) -> f64 {
    bytes as f64 / (1 << 20) as f64
}
