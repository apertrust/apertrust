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

//! The readouts in the app (decision 19; `docs/engine.md`, Readouts): what the engine
//! measures of the photo for a tool's page, as the tone equalizer's graph and Zones strip
//! draw its mask's histogram, AgX's and Sigmoid's strips the histogram of what their curve
//! reads, and Curves' curve and Levels' graph their input's.
//!
//! - **What it keeps:** each readout's latest reading, by tool and readout, dropped with
//!   the photo it measured. The graphs draw the kept one, while [`Readouts::of`], which
//!   the wand's readiness reads, hands out only those asked for now and not stale: a
//!   readout asked for again, its section opened once more, is stale until the session
//!   sends its reading again, counted anew where it went stale.
//! - **What it asks:** the session counts only what [`Command::Readouts`] names, so the app
//!   asks for the readouts the Tools panel draws now ([`wanted`]): a tool's, while its
//!   section is open in the tab shown and its selected tab holds a row drawing one, the
//!   band graph while the tab shows as the graph, the Zones strip, or AgX's or Sigmoid's
//!   strip, the one its values choose (`ProcessingTool::drawn_readout`), or Curves' curve
//!   or Levels' graph, whose one reading every tab draws from (decision 140); and every
//!   readout of a tool whose auto adjust computes, while its section is open, which its
//!   wand's readiness reads, as White balance's and Colour calibration's `chroma_grid`
//!   (decision 156); asked again as that changes ([`Readouts::ask`]).
//! - **What a compute waits for:** a tool's `Compute` changes the values its reading was
//!   counted from, so the reading is stale until a newer one comes; the tool's computes
//!   are drawn disabled from the press until it does ([`Readouts::computing`]), as the
//!   session refuses one with no current reading.

use apertrust_engine::session::{Command, ReadoutId, ReadoutReading, ToolState, Values};
use apertrust_plugin::{Histogram, ReadoutValue};
use apertrust_tools::{AutoAdjust, Controls, ProcessingTool, Row, Tab, Widget};
use apertrust_ui::components::ShownAs;
use eframe::egui;

use crate::Shell;
use crate::mirror::{Mirror, pending};
use crate::tool_panel::Panels;

/// The readouts' latest readings, and what the session was last asked to count.
#[derive(Debug, Default)]
pub struct Readouts {
    readings: Vec<ReadoutReading>,
    asked: Vec<ReadoutId>,
    /// Readouts asked for again whose kept reading predates it, until a new one comes.
    stale: Vec<ReadoutId>,
    computing: Vec<Computing>,
}

/// A compute sent whose effect no reading includes yet.
#[derive(Debug)]
struct Computing {
    /// The command's number.
    number: u64,
    tool: String,
    /// The tool's controls as the session last reported them before it, which its values
    /// equal where the compute changed nothing, so no render and no reading follows.
    before: Option<ToolState>,
}

impl Readouts {
    /// Keeps `reading`, its readout's latest: readings arrive in the order counted.
    pub fn receive(&mut self, reading: ReadoutReading) {
        // A reading counted through the compute includes its writes.
        (self.computing).retain(|sent| sent.tool != reading.tool || sent.number > reading.through);
        let same = |kept: &ReadoutReading| {
            (&kept.tool, &kept.readout) == (&reading.tool, &reading.readout)
        };
        self.readings.retain(|kept| !same(kept));
        (self.stale).retain(|id| (&id.tool, &id.readout) != (&reading.tool, &reading.readout));
        self.readings.push(reading);
    }

    /// Drops every reading kept: its photo has closed.
    pub fn forget(&mut self) {
        self.readings.clear();
        self.stale.clear();
        self.computing.clear();
    }

    /// A `Compute` of `tool`, numbered `number`, was sent on its controls `before`: until a
    /// reading of the tool counted through it comes, the tool's reading is stale.
    pub fn computing(&mut self, number: u64, tool: &str, before: Option<ToolState>) {
        let tool = tool.to_owned();
        self.computing.push(Computing {
            number,
            tool,
            before,
        });
    }

    /// Whether a compute of `tool` waits for a reading that includes it.
    pub fn waiting(&self, tool: &str) -> bool {
        self.computing.iter().any(|sent| sent.tool == tool)
    }

    /// The command `number` was refused: it changed nothing, so no reading follows.
    pub fn refused(&mut self, number: u64) {
        self.computing.retain(|sent| sent.number != number);
    }

    /// The session's `values`: a compute they include and leave the tool's controls as they
    /// were changed nothing, so no render and no reading follows.
    pub fn valued(&mut self, values: &Values) {
        self.computing.retain(|sent| {
            let now = (values.tools.iter()).find(|state| state.tool == sent.tool);
            sent.number > values.through || now != sent.before.as_ref()
        });
    }

    /// The histogram `tool`'s readout `readout` measured last, where it is one.
    pub fn histogram(&self, tool: &str, readout: &str) -> Option<&Histogram> {
        let reading = (self.readings.iter())
            .find(|reading| (reading.tool.as_str(), reading.readout.as_str()) == (tool, readout))?;
        match reading.value.as_ref()? {
            ReadoutValue::Histogram(histogram) => Some(histogram),
            ReadoutValue::Places(_) | ReadoutValue::Grid(_) => None,
        }
    }

    /// Every reading of `tool`'s readouts that has come, by readout, as its auto adjust's
    /// readiness reads them (`ProcessingTool::auto_adjust_ready`): its value, `None` where
    /// the session said it cannot come, as while its operation is not planned; only of the
    /// readouts asked for now and not stale, since one not asked for (its section closed)
    /// is not kept current, and a stale reading would veto a wand a current one allows.
    /// The graphs' accessors, [`Readouts::histogram`] among them, still hand out a stale
    /// one, until the session sends the reading again.
    pub fn of(&self, tool: &str) -> Vec<(&str, Option<&ReadoutValue>)> {
        (self.readings.iter())
            .filter(|reading| reading.tool == tool)
            .filter(|reading| {
                let is = |id: &&ReadoutId| id.tool == reading.tool && id.readout == reading.readout;
                self.asked.iter().any(|id| is(&id)) && !self.stale.iter().any(|id| is(&id))
            })
            .map(|reading| (reading.readout.as_str(), reading.value.as_ref()))
            .collect()
    }

    /// Whether a reading of `tool`'s readout `readout` has come, with a value.
    pub fn reading(&self, tool: &str, readout: &str) -> bool {
        self.histogram(tool, readout).is_some()
    }

    /// The command that asks the session to count `wanted`, unless it was asked already.
    /// A readout asked for again keeps its reading for the graphs but is marked stale, as it
    /// was not kept current while unasked: the session sends the reading again, counted
    /// anew where its key moved, and that one clears the mark.
    pub fn ask(&mut self, wanted: Vec<ReadoutId>) -> Option<Command> {
        (wanted != self.asked).then(|| {
            for id in wanted.iter().filter(|id| !self.asked.contains(id)) {
                let kept = (self.readings.iter())
                    .any(|reading| reading.tool == id.tool && reading.readout == id.readout);
                if kept && !self.stale.contains(id) {
                    self.stale.push(id.clone());
                }
            }
            self.asked = wanted.clone();
            Command::Readouts(wanted)
        })
    }
}

/// A histogram channel's counts as a graph draws them, one bar height a bin.
pub fn bins(counts: &[u32]) -> Vec<f32> {
    counts.iter().map(|&count| count as f32).collect()
}

/// Whether `row` draws its tool's readout: the band graph, shown as `shown` says, the
/// Zones strip, AgX's or Sigmoid's strip, a curve of points, Curves', or the levels graph,
/// Levels'.
pub fn draws_readout(row: &Row, shown: ShownAs) -> bool {
    match row {
        Row::Custom {
            widget: Widget::Equalizer,
            ..
        } => shown == ShownAs::Graph,
        Row::Custom {
            widget:
                Widget::ZonesHistogram
                | Widget::AgxCurve
                | Widget::SigmoidCurve
                | Widget::Curve
                | Widget::Levels,
            ..
        } => true,
        _ => false,
    }
}

/// The readouts the Tools panel draws now, of `tools`: each tool's readout its page draws
/// for the values `values` gives it (`ProcessingTool::drawn_readout`), where `drawn` says
/// its section is drawn open, and the tab `tab` says it shows selected for those values,
/// of those it shows, holds a row drawing it, as `shown` says its tabs of two views show;
/// and every readout of a tool whose auto adjust computes where its section is drawn open,
/// which its wand's readiness reads (decision 156).
pub fn wanted(
    tools: &[&dyn ProcessingTool],
    drawn: impl Fn(&dyn ProcessingTool) -> bool,
    values: impl Fn(&dyn ProcessingTool) -> Controls,
    tab: impl Fn(&dyn ProcessingTool, &Controls) -> Option<&'static Tab>,
    shown: impl Fn(&str) -> ShownAs,
) -> Vec<ReadoutId> {
    let mut wanted = Vec::new();
    for &tool in tools {
        let id = tool.definition().tool.id;
        let computes = matches!(tool.definition().auto_adjust, Some(AutoAdjust::Compute(_)));
        if computes && drawn(tool) {
            wanted.extend(
                (tool.definition().readouts.iter()).map(|readout| ReadoutId {
                    tool: id.to_owned(),
                    readout: readout.id.to_owned(),
                }),
            );
            continue;
        }
        let values = values(tool);
        let Some(readout) = tool.drawn_readout(&values) else {
            continue;
        };
        let Some(selected) = tab(tool, &values) else {
            continue;
        };
        let rows = flattened(selected.rows);
        if drawn(tool) && rows.iter().any(|row| draws_readout(row, shown(id))) {
            wanted.push(ReadoutId {
                tool: id.to_owned(),
                readout: readout.id.to_owned(),
            });
        }
    }
    wanted
}

/// The readouts the tools' pages draw in `ctx`'s window ([`wanted`]): a processing tool's
/// while the Tools panel is drawn, the tab shown holds it and its section is open, on the
/// tab `panels` has selected of those it shows for the values `mirror` holds, as Dynamic
/// range shows its chosen method's (decision 142), or the first More draws while it
/// hides that one ([`crate::more::tab_drawn`]).
pub fn shown(
    shell: &Shell,
    ctx: &egui::Context,
    panels: &Panels,
    mirror: &Mirror,
) -> Vec<ReadoutId> {
    let drawn = shell.panel_drawn(ctx);
    let open = |tool: &dyn ProcessingTool| {
        let definition = &tool.definition().tool;
        drawn
            && shell
                .shown_tab()
                .is_some_and(|tab| tab.holds(definition.id))
            && shell.section_open(definition)
    };
    let state = |tool: &dyn ProcessingTool| {
        let id = tool.definition().tool.id;
        mirror.values.tools.iter().find(|state| state.tool == id)
    };
    let values = |tool: &dyn ProcessingTool| {
        state(tool).map_or_else(|| tool.definition().defaults(), pending::values)
    };
    let tab = |tool: &dyn ProcessingTool, values: &Controls| {
        let (tabs, chosen) = panels.shown_tabs(tool, values);
        let id = tool.definition().tool.id;
        let more = state(tool).and_then(|state| shell.more(tool, state, &mirror.tool_image(id)));
        tabs.get(crate::more::tab_drawn(more.as_ref(), tabs.len(), chosen))
    };
    wanted(apertrust_tools::TOOLS, open, values, tab, |tool| {
        shell.shown_as(tool)
    })
}

/// `rows` and every row they hold, in order.
fn flattened(rows: &'static [Row]) -> Vec<&'static Row> {
    let mut all = Vec::new();
    for row in rows {
        all.push(row);
        all.extend(flattened(row.rows()));
    }
    all
}

#[cfg(test)]
mod tests {
    use apertrust_tools::processing::dynamic_range::DynamicRange;
    use apertrust_tools::processing::tone_equalizer::ToneEqualizer;

    use super::*;

    /// The tool's tab `tab` selected, of its definition's.
    fn at(tab: usize) -> impl Fn(&dyn ProcessingTool, &Controls) -> Option<&'static Tab> {
        move |tool, _| tool.definition().tool.tabs.get(tab)
    }

    /// Each tool's defaults.
    fn defaults(tool: &dyn ProcessingTool) -> Controls {
        tool.definition().defaults()
    }

    fn mask() -> ReadoutId {
        ReadoutId {
            tool: "tone_equalizer".to_owned(),
            readout: "mask_histogram".to_owned(),
        }
    }

    /// The tone equalizer's readout is asked for while its section is open, whichever view
    /// its bands show and whether or not its Zones group is open, whose strip is among the
    /// page's rows either way, so the group's wand and the sliders' have their reading;
    /// never for a closed section.
    #[test]
    fn a_readout_is_asked_for_while_a_row_draws_it() {
        let tools: [&dyn ProcessingTool; 1] = [&ToneEqualizer];
        let asked =
            |open: bool, shown: ShownAs| wanted(&tools, |_| open, defaults, at(0), |_| shown);
        assert_eq!(asked(true, ShownAs::Graph), [mask()]);
        assert_eq!(asked(true, ShownAs::Sliders), [mask()]);
        assert_eq!(asked(false, ShownAs::Graph), []);
        assert_eq!(asked(false, ShownAs::Sliders), []);
    }

    /// Dynamic range's readout is asked for while its section is open on Tones, whose strip
    /// draws it; never on Colours, nor a closed section.
    #[test]
    fn dynamic_range_s_readout_is_asked_for_while_its_strip_shows() {
        let tools: [&dyn ProcessingTool; 1] = [&DynamicRange];
        let asked = |open: bool, tab: usize| {
            wanted(&tools, |_| open, defaults, at(tab), |_| ShownAs::Sliders)
        };
        let strip = ReadoutId {
            tool: "dynamic_range".to_owned(),
            readout: "input_histogram".to_owned(),
        };
        assert_eq!(asked(true, 0), [strip]);
        assert_eq!(asked(true, 1), []);
        assert_eq!(asked(false, 0), []);
    }

    /// Under Sigmoid, Dynamic range shows Sigmoid's page, whose strip draws `sigmoid`'s
    /// readout: it is asked for, never AgX's, whichever of AgX's tabs was selected.
    #[test]
    fn dynamic_range_asks_for_sigmoid_s_readout_under_sigmoid() {
        use apertrust_tools::processing::dynamic_range::{METHOD, METHODS};
        let tools: [&dyn ProcessingTool; 1] = [&DynamicRange];
        let sigmoid = METHODS.iter().position(|m| *m == "sigmoid").unwrap();
        let chosen = |tool: &dyn ProcessingTool| {
            let mut values = tool.definition().defaults();
            let method = apertrust_tools::ControlValue::Choice(sigmoid as u32);
            values.set(METHOD, method);
            values
        };
        let panels = Panels::default();
        let tab = |tool: &dyn ProcessingTool, values: &Controls| {
            let (tabs, at) = panels.shown_tabs(tool, values);
            tabs.get(at)
        };
        let strip = ReadoutId {
            tool: "dynamic_range".to_owned(),
            readout: "sigmoid_input_histogram".to_owned(),
        };
        let asked = |open: bool| wanted(&tools, |_| open, chosen, tab, |_| ShownAs::Sliders);
        assert_eq!(asked(true), [strip]);
        assert_eq!(asked(false), []);
    }

    /// Curves' histogram is asked for while its section is open, the same on every tab, so
    /// a switch of tab asks for nothing new (decision 140); never for a closed section.
    #[test]
    fn curves_histogram_is_asked_the_same_on_every_tab() {
        use apertrust_tools::processing::curves::{self, Curves};
        let tools: [&dyn ProcessingTool; 1] = [&Curves];
        let asked = |open: bool, tab: usize| {
            wanted(&tools, |_| open, defaults, at(tab), |_| ShownAs::Graph)
        };
        let histogram = ReadoutId {
            tool: "curves".to_owned(),
            readout: curves::HISTOGRAM.to_owned(),
        };
        for tab in 0..5 {
            assert_eq!(asked(true, tab), std::slice::from_ref(&histogram), "{tab}");
            assert_eq!(asked(false, tab), [], "{tab}");
        }
    }

    /// A reading of a readout no longer asked for, as White balance's `chroma_grid` once its
    /// section has closed, is not handed to its wand's readiness: it would stay stale while
    /// an edit upstream changes what the photo holds.
    #[test]
    fn a_reading_no_longer_asked_for_is_not_handed_out() {
        let id = |tool: &str, readout: &str| ReadoutId {
            tool: tool.to_owned(),
            readout: readout.to_owned(),
        };
        let mut readouts = Readouts::default();
        readouts.ask(vec![id("white_balance", "chroma_grid")]);
        readouts.receive(ReadoutReading {
            tool: "white_balance".to_owned(),
            readout: "chroma_grid".to_owned(),
            through: 1,
            value: Some(ReadoutValue::Places(Vec::new())),
        });
        assert_eq!(readouts.of("white_balance").len(), 1);
        readouts.ask(vec![
            id("white_balance", "other"),
            id("exposure", "chroma_grid"),
        ]);
        assert!(readouts.of("white_balance").is_empty());
        readouts.ask(Vec::new());
        assert!(readouts.of("white_balance").is_empty());
    }

    /// A section closed and opened again, with a render between that moved what the readout
    /// counts, hands out no reading kept from before to the wand's readiness: the session
    /// sends one, counted anew, and it is that one it reads. A graph keeps drawing the kept
    /// one meanwhile.
    #[test]
    fn a_reading_kept_before_its_section_closed_is_not_handed_out_when_it_opens_again() {
        let reading = |through| ReadoutReading {
            tool: "tone_equalizer".to_owned(),
            readout: "mask_histogram".to_owned(),
            through,
            value: Some(ReadoutValue::Histogram(Histogram {
                range: [-8.0, 0.0],
                channels: vec![vec![0; 256]],
                pixels: through,
                percentiles: Vec::new(),
            })),
        };
        let drawn = |readouts: &Readouts| {
            (readouts.histogram("tone_equalizer", "mask_histogram")).map(|h| h.pixels)
        };
        let mut readouts = Readouts::default();
        readouts.ask(vec![mask()]);
        readouts.receive(reading(1));
        assert_eq!(readouts.of("tone_equalizer").len(), 1);
        readouts.ask(Vec::new());
        readouts.ask(vec![mask()]);
        assert!(readouts.of("tone_equalizer").is_empty());
        assert_eq!(drawn(&readouts), Some(1));
        readouts.receive(reading(2));
        assert_eq!(readouts.of("tone_equalizer").len(), 1);
        assert_eq!(drawn(&readouts), Some(2));
    }

    /// White balance's `chroma_grid`, which no row draws, is asked for while its section is
    /// open, on its every tab, so its wand can say whether the photo holds grey (decision
    /// 156); never for a closed section. Its reading is handed to the wand's readiness.
    #[test]
    fn white_balance_s_chroma_grid_is_asked_while_its_section_is_open() {
        use apertrust_plugin::Grid;
        use apertrust_tools::processing::white_balance::{CHROMA_GRID, WhiteBalance};
        let tools: [&dyn ProcessingTool; 1] = [&WhiteBalance];
        let asked = |open: bool| wanted(&tools, |_| open, defaults, at(0), |_| ShownAs::Sliders);
        let grid = ReadoutId {
            tool: "white_balance".to_owned(),
            readout: CHROMA_GRID.to_owned(),
        };
        assert_eq!(asked(true), [grid]);
        assert_eq!(asked(false), []);
        let mut readouts = Readouts::default();
        assert!(readouts.of("white_balance").is_empty());
        readouts.ask(asked(true));
        let value = ReadoutValue::Grid(Grid {
            range: [-1.0, 3.0],
            size: [1, 1],
            counts: vec![0],
            cells: 0,
        });
        readouts.receive(ReadoutReading {
            tool: "white_balance".to_owned(),
            readout: CHROMA_GRID.to_owned(),
            through: 1,
            value: Some(value.clone()),
        });
        assert_eq!(readouts.of("white_balance"), [(CHROMA_GRID, Some(&value))]);
        assert!(readouts.of("exposure").is_empty());
    }

    /// The session is asked once per change of what the panel draws, and a reading keeps
    /// only its readout's newest.
    #[test]
    fn the_session_is_asked_as_the_readouts_drawn_change() {
        let mut readouts = Readouts::default();
        assert_eq!(readouts.ask(Vec::new()), None);
        assert_eq!(
            readouts.ask(vec![mask()]),
            Some(Command::Readouts(vec![mask()]))
        );
        assert_eq!(readouts.ask(vec![mask()]), None);
        assert_eq!(
            readouts.ask(Vec::new()),
            Some(Command::Readouts(Vec::new()))
        );
        let reading = |pixels| ReadoutReading {
            tool: "tone_equalizer".to_owned(),
            readout: "mask_histogram".to_owned(),
            through: 1,
            value: Some(ReadoutValue::Histogram(Histogram {
                range: [-8.0, 0.0],
                channels: vec![vec![0; 256]],
                pixels,
                percentiles: Vec::new(),
            })),
        };
        readouts.receive(reading(1));
        readouts.receive(reading(2));
        let kept = readouts.histogram("tone_equalizer", "mask_histogram");
        assert_eq!(kept.map(|histogram| histogram.pixels), Some(2));
        readouts.forget();
        assert_eq!(readouts.histogram("tone_equalizer", "mask_histogram"), None);
    }

    fn reading(through: u64) -> ReadoutReading {
        ReadoutReading {
            tool: "tone_equalizer".to_owned(),
            readout: "mask_histogram".to_owned(),
            through,
            value: None,
        }
    }

    /// A compute waits for a reading of its tool counted through it: an earlier one, or
    /// another tool's, leaves it waiting, and the photo's closing ends it.
    #[test]
    fn a_compute_waits_for_a_reading_counted_through_it() {
        let mut readouts = Readouts::default();
        readouts.computing(5, "tone_equalizer", None);
        assert!(readouts.waiting("tone_equalizer"));
        assert!(!readouts.waiting("dynamic_range"));
        readouts.receive(reading(4));
        assert!(readouts.waiting("tone_equalizer"));
        readouts.receive(ReadoutReading {
            tool: "dynamic_range".to_owned(),
            ..reading(9)
        });
        assert!(readouts.waiting("tone_equalizer"));
        readouts.receive(reading(5));
        assert!(!readouts.waiting("tone_equalizer"));
        readouts.computing(6, "tone_equalizer", None);
        readouts.forget();
        assert!(!readouts.waiting("tone_equalizer"));
    }

    /// A refused compute changed nothing, so no reading follows: it stops waiting, and
    /// only the refused one.
    #[test]
    fn a_refused_compute_stops_waiting() {
        let mut readouts = Readouts::default();
        readouts.computing(5, "tone_equalizer", None);
        readouts.refused(4);
        assert!(readouts.waiting("tone_equalizer"));
        readouts.refused(5);
        assert!(!readouts.waiting("tone_equalizer"));
    }

    /// A compute the session's values include that left the tool's controls as they were
    /// changed nothing, so no reading follows and it stops waiting; one that changed them,
    /// or that the values do not include yet, keeps waiting for its reading.
    #[test]
    fn a_compute_that_changed_nothing_stops_waiting() {
        let mut values = crate::testing::mirror::mirror().values;
        let tool = "tone_equalizer";
        let before = (values.tools.iter()).find(|state| state.tool == tool);
        let before = before.cloned();
        assert!(before.is_some());
        let mut readouts = Readouts::default();
        readouts.computing(5, tool, before);
        values.through = 4;
        readouts.valued(&values);
        assert!(readouts.waiting(tool), "the values do not include it yet");
        values.through = 5;
        let state = values.tools.iter_mut().find(|state| state.tool == tool);
        let state = state.expect("the Tone equalizer among the tools");
        state.enabled = !state.enabled;
        readouts.valued(&values);
        assert!(readouts.waiting(tool), "it changed the controls");
        let state = values.tools.iter_mut().find(|state| state.tool == tool);
        let state = state.expect("the Tone equalizer among the tools");
        state.enabled = !state.enabled;
        readouts.valued(&values);
        assert!(!readouts.waiting(tool), "it changed nothing");
    }
}
