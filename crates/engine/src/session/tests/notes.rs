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

//! An operation's notes as the values report them (decision 171): in the state of the tool
//! that owns the instance, turning on its warning of the note's id, none for a tool off
//! or hidden; Lens correction's Lensfun method's among them with its corrections done, on
//! the synthetic photo and on the corpus's two Panasonic DC-S5M2 raws; and rawprepare's
//! invalid white point on Raw Black/White Point's line.

use apertrust_operations::lens::{self, CORRECTIONS_DONE, LENSFUN, MODIFY_FLAGS};
use apertrust_plugin::{
    Domain, ImageDesc, Kernel, Kind, Manifest, Note, NoteKind, Param, PrepareError, Prepared,
    Schema, Slot, Stage,
};
use apertrust_tools::{Computed, End, LineStart};

use super::*;

/// What [`Noting`] says while its amount is above 0.
const NOTED: &str = "noted";

/// An operation that runs no pass, so the plan leaves it out, and notes [`NOTED`] while
/// its amount is above 0.
struct Noting;

static NOTING_MANIFEST: Manifest = Manifest {
    id: "noting",
    version: 1,
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 99.5,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: None,
    notes: &[NOTED],
};

static NOTING_SCHEMA: Schema = Schema {
    version: 1,
    params: &[Param {
        name: "amount",
        kind: Kind::Float {
            default: 0.0,
            min: 0.0,
            max: 1.0,
        },
    }],
};

static NOTING_KERNEL: Kernel = Kernel {
    name: "noting",
    wgsl: "",
    derivatives: false,
};

impl Operation for Noting {
    fn manifest(&self) -> &'static Manifest {
        &NOTING_MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &NOTING_SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &NOTING_KERNEL
    }

    fn defaults(&self, _: &ImageContext) -> ParamValues {
        NOTING_SCHEMA.defaults()
    }

    fn prepare(
        &self,
        params: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let mut prepared = Prepared::per_pixel(input, Vec::new(), Vec::new());
        prepared.passes.clear();
        if params.float("amount") > 0.0 {
            prepared.notes.push(Note {
                id: NOTED,
                kind: NoteKind::Warning,
                text: "the noting operation: noted".to_owned(),
            });
        }
        Ok(prepared)
    }
}

/// Every operation, and [`Noting`].
fn with_noting() -> &'static [&'static dyn Operation] {
    let mut operations = OPERATIONS.to_vec();
    operations.push(&Noting);
    Box::leak(operations.into_boxed_slice())
}

/// A switched tool whose Amount drives [`Noting`]'s, with a warning line of [`NOTED`] and
/// of a warning no note holds.
struct Noted;

static NOTED_DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "noted",
        &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("amount")),
                Row::Line {
                    start: LineStart::Warning(&[NOTED, "unnoted"]),
                    readouts: &[],
                    end: &[End::Show("exposure")],
                },
            ],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &[Control {
        id: "amount",
        kind: ControlKind::Number {
            min: 0.0,
            max: 1.0,
            step: 0.01,
            default: 0.5,
        },
        unit: None,
        unported: false,
    }],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

static NOTED_OWNS: [Owned; 1] = [Owned::new("noting", "amount")];

impl ProcessingTool for Noted {
    fn definition(&self) -> &'static ProcessingDefinition {
        &NOTED_DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &NOTED_OWNS
    }

    fn noted(&self) -> &'static [&'static str] {
        &[NOTED]
    }

    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        let amount = values.number("amount").unwrap_or(0.5);
        vec![Setting::new("noting", "amount", Value::Float(amount))]
    }
}

/// The state of `tool` in the last values among `events`.
fn tool_state<'v>(events: &'v [Event], tool: &str) -> &'v ToolState {
    let values = values(events);
    (values.tools.iter())
        .find(|state| state.tool == tool)
        .unwrap_or_else(|| panic!("{tool} in {values:?}"))
}

/// The ids of `state`'s notes and of the warnings it shows.
fn noted_and_on(state: &ToolState) -> (Vec<&'static str>, Vec<&'static str>) {
    let notes = state.notes.iter().map(|note| note.id).collect();
    let on = (state.warnings.iter()).filter(|warning| warning.on);
    (notes, on.map(|warning| warning.id).collect())
}

/// A note turns on its tool's warning of the same id, and only that one, while the
/// tool's instance renders; with the operation noting nothing, or the tool off or hidden,
/// none.
#[test]
fn a_note_turns_on_its_tool_s_warning_line_of_its_id() {
    let path = scratch("noted");
    let mut driven = Driven::among(gpu(), with_noting(), &[&Noted], ViewOptions::default());
    let opened = driven.open(&path);
    // Off, as a switched tool starts: nothing renders, so no note.
    let off = tool_state(&opened, "noted");
    assert!(!off.enabled);
    assert_eq!(noted_and_on(off), (vec![], vec![]));
    let amount = |value| Command::SetControl {
        tool: "noted".to_owned(),
        control: "amount".to_owned(),
        value: ControlValue::Number(value),
        done: true,
    };
    let events = driven.run([amount(0.25)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let state = tool_state(&events, "noted");
    assert!(state.enabled);
    assert_eq!(noted_and_on(state), (vec![NOTED], vec![NOTED]));
    assert_eq!(
        state.notes,
        [Note {
            id: NOTED,
            kind: NoteKind::Warning,
            text: "the noting operation: noted".to_owned(),
        }]
    );
    // The operation noting nothing turns the warning off again.
    let events = driven.run([amount(0.0)]);
    assert_eq!(noted_and_on(tool_state(&events, "noted")), (vec![], vec![]));
    let events = driven.run([amount(0.75)]);
    assert_eq!(
        noted_and_on(tool_state(&events, "noted")),
        (vec![NOTED], vec![NOTED])
    );
    // Hidden, and then off, it renders nothing, so it notes nothing.
    let events = driven.run([hide("noted", true)]);
    assert_eq!(noted_and_on(tool_state(&events, "noted")), (vec![], vec![]));
    let events = driven.run([hide("noted", false)]);
    assert_eq!(
        noted_and_on(tool_state(&events, "noted")),
        (vec![NOTED], vec![NOTED])
    );
    let events = driven.run([Command::Enable {
        tool: "noted".to_owned(),
        on: false,
    }]);
    let state = tool_state(&events, "noted");
    assert!(!state.enabled);
    assert_eq!(noted_and_on(state), (vec![], vec![]));
    driven.writes();
    remove(&path);
}

/// Raw Black/White Point shows "Invalid white point" while the white point is not above
/// every black level, from rawprepare's note, darktable 5.8's warning: at a black, below
/// one and then valid again; never on the photo's own levels.
#[test]
fn raw_black_white_point_warns_of_a_white_point_not_above_the_black_levels() {
    use apertrust_tools::processing::raw_black_white_point::{
        BLACK, INVALID_WHITE_POINT, RawBlackWhitePoint, WHITE,
    };
    const TOOL: &str = "raw_black_white_point";
    let level = |control: &str, value| Command::SetControl {
        tool: TOOL.to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done: true,
    };
    let path = scratch("invalid-white");
    let mut driven = Driven::new(&[&RawBlackWhitePoint]);
    let opened = driven.open(&path);
    assert_eq!(noted_and_on(tool_state(&opened, TOOL)), (vec![], vec![]));
    let invalid = (vec![INVALID_WHITE_POINT], vec![INVALID_WHITE_POINT]);
    // At the photo's blacks, 0.
    let events = driven.run([level(WHITE, 0.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let state = tool_state(&events, TOOL);
    assert_eq!(noted_and_on(state), invalid);
    assert_eq!(state.notes[0].kind, NoteKind::Warning);
    // Below one black, above the others; then one above it, valid.
    let events = driven.run([level(BLACK[0], 100.0), level(WHITE, 50.0)]);
    assert_eq!(noted_and_on(tool_state(&events, TOOL)), invalid);
    let events = driven.run([level(WHITE, 101.0)]);
    assert_eq!(noted_and_on(tool_state(&events, TOOL)), (vec![], vec![]));
    driven.writes();
    remove(&path);
}

/// The camera on which the synthetic photos are taken for [`Lumix`]: lensfun's
/// Panasonic DMC-G1, a crop factor of 2.
const CAMERA_G1: &str = "DMC-G1";

/// A switched tool that binds `lens`'s Lensfun method for the Lumix 14-45mm on a DMC-G1,
/// or for a lens lensfun's database lacks, or with the photo's own names, which the
/// synthetic photo's metadata leaves empty, or on the photo's camera and settings with the
/// Lumix S 20-60mm, as a person picks a lens by hand; or the only manual vignette method,
/// which gives no note; the corrections done shown, and a warning line of the notes it
/// can give.
struct Lumix;

/// Lumix's lenses, by its Lens, and only manual vignette.
const LUMIX_LENSES: [&str; 5] = [
    "lumix_14_45",
    "unknown",
    "photos_own",
    "lumix_s_20_60",
    "only_vignette",
];

static LUMIX_DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "lumix",
        &[Tab {
            id: None,
            rows: &[
                Row::Choice {
                    control: "lens",
                    style: ChoiceStyle::List,
                    end: &[],
                },
                Row::Computed(Computed {
                    id: CORRECTIONS_DONE,
                    operation: "lens",
                    unit: None,
                    decimals: 0,
                }),
                Row::Line {
                    // Every note the operation lists has a line, as the tools' check holds
                    // a tool that owns `lens` to.
                    start: LineStart::Warning(&LUMIX_NOTED),
                    readouts: &[],
                    end: &[End::Show("exposure")],
                },
            ],
        }],
    ),
    controls: &[Control {
        id: "lens",
        kind: ControlKind::Choice {
            options: &LUMIX_LENSES,
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    }],
    ..NOTED_DEFINITION
};

static LUMIX_OWNS: [Owned; 6] = [
    Owned::new("lens", "method"),
    Owned::new("lens", "camera"),
    Owned::new("lens", "lens"),
    Owned::new("lens", "focal"),
    Owned::new("lens", "aperture"),
    Owned::new("lens", "distance"),
];

/// The notes the lens operation lists, each the id of [`Lumix`]'s warning line it turns on.
static LUMIX_NOTED: [&str; 6] = [
    "database_unavailable",
    "camera_not_detected",
    "camera_not_found",
    "lens_not_detected",
    "lens_not_found",
    "shading_overcorrected",
];

impl ProcessingTool for Lumix {
    fn definition(&self) -> &'static ProcessingDefinition {
        &LUMIX_DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &LUMIX_OWNS
    }

    fn noted(&self) -> &'static [&'static str] {
        &LUMIX_NOTED
    }

    /// The Lensfun method, every correction as the operation's defaults ask, on the DMC-G1
    /// at 20 mm, f/5.6 and 1000 m, but with the photo's names for `photos_own`, and the
    /// photo's camera and settings for `lumix_s_20_60`; only manual vignette for
    /// `only_vignette`.
    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        let method = Setting::new("lens", "method", Value::Choice(LENSFUN));
        let lens = match values.choice("lens").unwrap_or(0) {
            0 => "Lumix G Vario 14-45mm f/3.5-5.6 Asph. Mega",
            1 => "no such lens at all",
            2 => return vec![method],
            3 => {
                let lens = Value::Text("Lumix S 20-60/F3.5-5.6".to_owned());
                return vec![method, Setting::new("lens", "lens", lens)];
            }
            _ => {
                let only_vignette = Value::Choice(lens::ONLY_VIGNETTE);
                return vec![Setting::new("lens", "method", only_vignette)];
            }
        };
        vec![
            method,
            Setting::new("lens", "camera", Value::Text(CAMERA_G1.to_owned())),
            Setting::new("lens", "lens", Value::Text(lens.to_owned())),
            Setting::new("lens", "focal", Value::Float(20.0)),
            Setting::new("lens", "aperture", Value::Float(5.6)),
            Setting::new("lens", "distance", Value::Float(1000.0)),
        ]
    }
}

fn lumix(lens: u32) -> Command {
    Command::SetControl {
        tool: "lumix".to_owned(),
        control: "lens".to_owned(),
        value: ControlValue::Choice(lens),
        done: true,
    }
}

/// The option of `modify_flags` that `state`'s corrections done name.
fn corrections_done(state: &ToolState) -> Option<&'static str> {
    let [done] = state.computed.as_slice() else {
        panic!("one computed value: {state:?}");
    };
    assert_eq!(done.id, CORRECTIONS_DONE);
    done.value.map(|value| MODIFY_FLAGS[value as usize])
}

/// The values report carry the Lensfun method's notes in the state of the tool that binds
/// it, and its corrections done: the shading warning where the camera compensated its
/// shading and the lens has a vignetting calibration, every correction done; a lens the
/// database lacks, none done; no camera in the photo's metadata. None while the tool is
/// off or hidden, and none for the photo that compensated nothing.
#[test]
fn the_values_carry_lens_correction_s_notes_and_corrections_done() {
    let path = scratch("lensfun").with_file_name("shaded.ARW");
    let mut driven = Driven::new(&[&Lumix]);
    let opened = driven.open(&path);
    let off = tool_state(&opened, "lumix");
    assert_eq!(noted_and_on(off), (vec![], vec![]));
    // Off, nothing renders lens, so it computes nothing.
    assert_eq!(corrections_done(off), None);

    let events = driven.run([lumix(0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let state = tool_state(&events, "lumix");
    let shading = vec!["shading_overcorrected"];
    assert_eq!(noted_and_on(state), (shading.clone(), shading.clone()));
    let [note] = state.notes.as_slice() else {
        unreachable!()
    };
    assert_eq!(note.kind, NoteKind::Warning);
    assert!(
        note.text.contains("vignetting may be overcorrected"),
        "{note:?}"
    );
    assert_eq!(corrections_done(state), Some("all"));

    // A lens lensfun lacks: not applied, so the plan leaves lens out, and nothing done.
    let events = driven.run([lumix(1)]);
    let state = tool_state(&events, "lumix");
    let not_found = vec!["lens_not_found"];
    assert_eq!(noted_and_on(state), (not_found.clone(), not_found));
    assert_eq!(state.notes[0].kind, NoteKind::NotApplied);
    assert_eq!(corrections_done(state), Some("none"));
    // The photo's own names, which the synthetic photo's metadata leaves empty.
    let events = driven.run([lumix(2)]);
    let state = tool_state(&events, "lumix");
    let no_camera = vec!["camera_not_detected"];
    assert_eq!(noted_and_on(state), (no_camera.clone(), no_camera));
    // Only manual vignette gives no note, so plans none for one, but its corrections done
    // still get their plan.
    let events = driven.run([lumix(4)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let state = tool_state(&events, "lumix");
    assert_eq!(noted_and_on(state), (vec![], vec![]));
    assert_eq!(corrections_done(state), Some("none"));

    // Hidden or off, the tool renders nothing, so it reports no note.
    let events = driven.run([lumix(0), hide("lumix", true)]);
    let state = tool_state(&events, "lumix");
    assert_eq!(noted_and_on(state), (vec![], vec![]));
    assert_eq!(corrections_done(state), None);
    let events = driven.run([hide("lumix", false)]);
    assert_eq!(
        noted_and_on(tool_state(&events, "lumix")),
        (shading.clone(), shading)
    );
    let events = driven.run([Command::Enable {
        tool: "lumix".to_owned(),
        on: false,
    }]);
    let state = tool_state(&events, "lumix");
    assert!(!state.enabled);
    assert_eq!(noted_and_on(state), (vec![], vec![]));
    driven.writes();
    remove(&path);

    // On a photo whose camera compensated nothing, every correction and no warning.
    let path = scratch("lensfun-plain");
    let mut driven = Driven::new(&[&Lumix]);
    driven.open(&path);
    let events = driven.run([lumix(0)]);
    let state = tool_state(&events, "lumix");
    assert_eq!(noted_and_on(state), (vec![], vec![]));
    assert_eq!(corrections_done(state), Some("all"));
    driven.writes();
    remove(&path);
}

/// The values report plans for the notes only up to an instance that can give one: Lens
/// correction's with the Lensfun method, never with the embedded method or only manual
/// vignette, which give none; an operation that does not say, as [`Noting`], while its
/// manifest lists a note, and none whose manifest lists none, as exposure.
#[test]
fn the_notes_are_planned_only_up_to_an_instance_that_can_give_one() {
    let image = ImageContext::full(600, 400);
    let with = |operation: &'static dyn Operation, method: Option<u32>| {
        let mut params = ParamValues::default();
        if let Some(method) = method {
            params.set("method", Value::Choice(method));
        }
        pipeline::Instance {
            operation,
            params,
            number: 0,
            second_slot: false,
        }
    };
    let id = |instances: &[pipeline::Instance]| {
        let noting = crate::session::notes::noting(instances, &image);
        noting.map(|instance| instance.operation.manifest().id)
    };
    for (method, planned) in [
        (LENSFUN, Some("lens")),
        (lens::EMBEDDED_METADATA, None),
        (lens::ONLY_VIGNETTE, None),
    ] {
        let instances = [with(&lens::Lens, Some(method))];
        assert_eq!(
            id(&instances),
            planned,
            "{}",
            lens::METHODS[method as usize]
        );
    }
    let exposure = (OPERATIONS.iter())
        .find(|operation| operation.manifest().id == "exposure")
        .unwrap();
    assert!(exposure.manifest().notes.is_empty());
    let lensfun = with(&lens::Lens, Some(LENSFUN));
    let embedded = with(&lens::Lens, Some(lens::EMBEDDED_METADATA));
    assert_eq!(id(&[lensfun.clone(), with(*exposure, None)]), Some("lens"));
    assert_eq!(id(&[embedded.clone(), with(*exposure, None)]), None);
    assert_eq!(id(&[lensfun, with(&Noting, None)]), Some("noting"));
    assert_eq!(id(&[embedded, with(&Noting, None)]), Some("noting"));
}

/// The two Panasonic DC-S5M2 raws of the raw.pixls.us corpus, whose camera applied its
/// shading compensation (The shading warning, `docs/ports/lens-lensfun.md`).
const S5M2: [&str; 2] = [
    "Panasonic/DC-S5M2/P1126458_mechanical.RW2",
    "Panasonic/DC-S5M2/P1126473_96MP.RW2",
];

/// The shading warning on the corpus: each DC-S5M2 raw, which records its embedded
/// corrections, so Lens correction picks those, warns once the Lensfun method is picked
/// with a lens lensfun has a vignetting calibration for, every correction asked for; on
/// its own names lensfun finds no lens. Then the plan the warning takes, timed as the
/// values report plans it, on the first raw.
#[test]
#[ignore = "needs the raw.pixls.us corpus: cargo test --release -p apertrust-engine --lib \
            -- s5m2 --ignored --nocapture"]
fn the_s5m2_raws_warn_of_their_shading_once_the_lensfun_method_is_picked() {
    let corpus = std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    );
    for (at, name) in S5M2.iter().enumerate() {
        // A link to the raw in a folder of the test's own, so no edit is left beside it.
        let path = scratch(&format!("s5m2-{at}")).with_extension("RW2");
        std::fs::hard_link(corpus.join(name), &path)
            .or_else(|_| std::fs::copy(corpus.join(name), &path).map(|_| ()))
            .expect("the corpus raw");
        let mut driven = Driven::new(&[&Lumix]);
        driven.engine.load = open::files();
        let mut opened = driven.run([
            Command::Open(path.clone()),
            Command::Resize {
                width: 640,
                height: 480,
            },
        ]);
        opened.extend(driven.settle());
        assert!(failures(&opened).is_empty(), "{name}: {opened:?}");
        let image = &driven.engine.open.as_ref().unwrap().image;
        let camera = image.camera.as_ref().expect("a raw's");
        assert!(camera.shading_compensation, "{name}");
        assert!(camera.lens_correction.is_some(), "{name}");
        assert_eq!(noted_and_on(tool_state(&opened, "lumix")), (vec![], vec![]));
        // On its own names: lensfun's database has no Samyang 35-150mm F2-2.8, the lens
        // both were taken with, so the method is not applied, and nothing warns.
        let events = driven.run([lumix(2)]);
        assert!(failures(&events).is_empty(), "{name}: {events:?}");
        let state = tool_state(&events, "lumix");
        let not_found = vec!["lens_not_found"];
        assert_eq!(
            noted_and_on(state),
            (not_found.clone(), not_found),
            "{name}"
        );
        assert_eq!(corrections_done(state), Some("none"), "{name}");
        println!("{name}: {}", state.notes[0].text);
        // The Lumix S 20-60mm picked, calibrated for vignetting at its 35 mm: it warns.
        let events = driven.run([lumix(3)]);
        assert!(failures(&events).is_empty(), "{name}: {events:?}");
        let state = tool_state(&events, "lumix");
        let shading = vec!["shading_overcorrected"];
        assert_eq!(noted_and_on(state), (shading.clone(), shading), "{name}");
        let done = corrections_done(state).expect("computed");
        assert!(
            done.contains("vignetting") || done == "all",
            "{name}: {done}"
        );
        println!("{name}: {}, corrections done {done}", state.notes[0].text);
        if at == 0 {
            time_the_plan(&driven);
        }
        driven.writes();
        remove(&path);
    }
}

/// The values report's plan up to lens on the open photo, as it takes its notes and its
/// corrections done, the operations before lens alone, lens's `prepare` and its geometry
/// alone, and the report of the notes with the embedded method and with only manual
/// vignette, each timed 50 times after 5 to warm up: the median, the least and the most.
fn time_the_plan(driven: &Driven) {
    let engine = &driven.engine;
    let open = engine.open.as_ref().unwrap();
    let live =
        crate::session::photo_mode::live(&open.image, open.photo_mode.as_ref(), open.view.as_ref());
    let bound = edit::instances(&open.shown(), engine.operations, &engine.tools, &live);
    let timed = |what: &str, run: &mut dyn FnMut()| {
        let mut times = Vec::new();
        for at in 0..55 {
            let start = Instant::now();
            run();
            if at >= 5 {
                times.push(start.elapsed().as_secs_f64() * 1e3);
            }
        }
        times.sort_by(f64::total_cmp);
        let (median, min, max) = (times[times.len() / 2], times[0], times[times.len() - 1]);
        let runs = times.len();
        println!("{what}: {median:.3} ms (median of {runs}; min {min:.3}, max {max:.3})");
    };
    timed(
        "the plan up to lens, for its notes and computed values",
        &mut || {
            let mut plans =
                crate::session::values::UpTo::new(&bound.instances, &live, open.raw.sensor);
            let noted = crate::session::notes::noted(&mut plans, &engine.tools);
            assert_eq!(noted.len(), 1);
            assert_eq!(noted[0].note.id, "shading_overcorrected");
            let plan = plans.plan(lens::MANIFEST.id).expect("planned");
            assert!(plan.operations.iter().any(|op| op.id == "lens"));
        },
    );
    // The operations before lens, planned alone.
    let lens_slot = lens::MANIFEST.slot;
    let before: Vec<_> = (bound.instances.iter())
        .filter(|instance| instance.slot().pipeline_order(&lens_slot).is_lt())
        .cloned()
        .collect();
    timed("the plan up to the operation before lens", &mut || {
        let limits = &pipeline::Limits::NONE;
        pipeline::plan(&before, &live, open.raw.sensor, Pipe::Export, limits).expect("planned");
    });
    // Lens's own share: its `prepare` on the plan's input to it.
    let mut plans = crate::session::values::UpTo::new(&bound.instances, &live, open.raw.sensor);
    let plan = plans.plan(lens::MANIFEST.id).expect("planned");
    let at = (plan.operations.iter())
        .position(|op| op.id == "lens")
        .unwrap();
    let input = plan.operations[at - 1].output_desc;
    let instance = (bound.instances.iter())
        .find(|instance| instance.operation.manifest().id == "lens")
        .unwrap();
    let params = (lens::SCHEMA.resolve_over(&lens::defaults(&live), &instance.params)).unwrap();
    timed("lens's prepare", &mut || {
        let prepared = lens::prepare(&params, &live, &input).expect("prepared");
        assert_eq!(prepared.notes.len(), 1);
    });
    timed("lens's geometry", &mut || {
        assert!(lens::Lens.geometry(&params, &live).is_some());
    });
    // The report of the notes with the embedded method, and with only manual vignette.
    for method in [lens::EMBEDDED_METADATA, lens::ONLY_VIGNETTE] {
        let mut instances = bound.instances.clone();
        let lens_at = (instances.iter())
            .position(|instance| instance.operation.manifest().id == "lens")
            .unwrap();
        instances[lens_at]
            .params
            .set("method", Value::Choice(method));
        let what = format!(
            "the notes with the {} method",
            lens::METHODS[method as usize]
        );
        timed(&what, &mut || {
            let mut plans = crate::session::values::UpTo::new(&instances, &live, open.raw.sensor);
            assert!(crate::session::notes::noted(&mut plans, &engine.tools).is_empty());
        });
    }
}
