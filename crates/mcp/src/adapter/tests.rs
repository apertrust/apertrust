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

//! The MCP tools through the adapter, with no stdio, on a session whose raws are the tools
//! crate's synthetic photo (`session::testing`), its edit read and written beside the path
//! as any. Each needs a GPU adapter; a software one counts, and with none they pass,
//! saying so.

use apertrust_engine::sidecar;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

use super::*;
use crate::testing::{adapter, adapter_among, adapter_of};

/// A photo's file in a folder of the test's own, which the synthetic session opens as a
/// raw whatever it holds.
fn photo(folder: &Path) -> PathBuf {
    let path = folder.join("photo.CR2");
    std::fs::write(&path, b"").unwrap();
    path
}

/// Calls `name` with `arguments`: its JSON reply, or its error result's words.
fn call(adapter: &mut Adapter, name: &str, arguments: Value) -> Result<Value, String> {
    let Value::Object(arguments) = arguments else {
        panic!("arguments are an object");
    };
    match adapter.call(name, Some(arguments)).expect("an MCP tool") {
        Ok(Reply::Json(json)) => Ok(json),
        Ok(Reply::Image { json, .. }) => Ok(json),
        Err(words) => Err(words),
    }
}

fn open(adapter: &mut Adapter, path: &Path) -> u64 {
    let opened = call(adapter, "open_photo", json!({ "path": path })).unwrap();
    opened["through"].as_u64().unwrap()
}

/// Sets Exposure's exposure to `ev`, noted `note`.
fn brighten(adapter: &mut Adapter, ev: f32, note: &str, seen: u64) -> Result<Value, String> {
    let writes = json!([{ "tool": "exposure", "control": "exposure", "value": ev }]);
    call(
        adapter,
        "edit",
        json!({ "writes": writes, "note": note, "seen": seen }),
    )
}

/// The newest steps of the photo's history as `get_state` gives them.
fn history(adapter: &mut Adapter) -> Vec<Value> {
    let state = call(adapter, "get_state", json!({})).unwrap();
    state["history"].as_array().unwrap().clone()
}

/// An edit is one Assistant step with its note, saved beside the photo, its values in
/// `get_state`; a second edit is a second step, never merged into the first.
#[test]
fn an_edit_is_one_assistant_step_saved_and_a_second_another() {
    let Some(mut adapter) = adapter(Level::Edit) else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let path = photo(folder.path());
    let through = open(&mut adapter, &path);
    let steps = history(&mut adapter).len();

    let first = brighten(&mut adapter, 1.0, "Brighter for the shadows", through).unwrap();
    assert_eq!(first["changed"], true);
    assert!(sidecar::path_for(&path).is_file(), "saved beside the photo");
    let state = call(&mut adapter, "get_state", json!({})).unwrap();
    let exposure = (state["tools"].as_array().unwrap().iter())
        .find(|tool| tool["tool"] == "exposure")
        .unwrap();
    assert_eq!(exposure["values"]["exposure"], 1.0);
    let newest = &state["history"][0];
    assert_eq!(newest["source"], "assistant");
    assert_eq!(newest["note"], "Brighter for the shadows");
    assert_eq!(newest["tools"], json!(["exposure"]));

    let seen = first["through"].as_u64().unwrap();
    brighten(&mut adapter, 1.5, "A little more", seen).unwrap();
    let steps_now = history(&mut adapter);
    assert_eq!(steps_now.len(), steps + 2, "two steps, not merged");
    assert_eq!(steps_now[0]["note"], "A little more");
    assert_eq!(steps_now[1]["note"], "Brighter for the shadows");
}

/// Undo takes back the agent's own newest step; it is refused where the newest step is
/// not this run's, as a fresh photo's default step, or another run's Assistant step.
#[test]
fn undo_takes_back_its_own_step_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = photo(folder.path());
    {
        let Some(mut adapter) = adapter(Level::Edit) else {
            return;
        };
        let through = open(&mut adapter, &path);
        let refused = call(&mut adapter, "undo", json!({})).unwrap_err();
        assert!(refused.starts_with("Not your change"), "{refused}");
        brighten(&mut adapter, 1.0, "Brighter", through).unwrap();
        let steps = history(&mut adapter).len();
        call(&mut adapter, "undo", json!({})).unwrap();
        let after = history(&mut adapter);
        assert_eq!(after.len(), steps - 1, "the step taken back");
        assert!(after.iter().all(|step| step["source"] != "assistant"));
        let state = call(&mut adapter, "get_state", json!({})).unwrap();
        let exposure = (state["tools"].as_array().unwrap().iter())
            .find(|tool| tool["tool"] == "exposure")
            .unwrap();
        assert_ne!(exposure["values"]["exposure"], 1.0);
        // Its step again, left for the next run.
        let state_through = state["through"].as_u64().unwrap();
        brighten(&mut adapter, 1.0, "Brighter again", state_through).unwrap();
    }
    let Some(mut adapter) = adapter(Level::Edit) else {
        return;
    };
    open(&mut adapter, &path);
    assert_eq!(history(&mut adapter)[0]["source"], "assistant");
    let refused = call(&mut adapter, "undo", json!({})).unwrap_err();
    assert!(refused.starts_with("Not your change"), "{refused}");
}

/// Its own step stays its own across photos: an edit of one photo, another opened, the
/// first opened again, and the undo takes the edit back.
#[test]
fn undo_takes_back_its_own_step_after_the_photo_is_opened_again() {
    let Some(mut adapter) = adapter(Level::Edit) else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let first = photo(folder.path());
    let second = folder.path().join("other.CR2");
    std::fs::write(&second, b"").unwrap();

    let through = open(&mut adapter, &first);
    brighten(&mut adapter, 1.0, "Brighter", through).unwrap();
    open(&mut adapter, &second);
    open(&mut adapter, &first);
    assert_eq!(history(&mut adapter)[0]["note"], "Brighter");

    call(&mut adapter, "undo", json!({})).unwrap();
    let state = call(&mut adapter, "get_state", json!({})).unwrap();
    let exposure = (state["tools"].as_array().unwrap().iter())
        .find(|tool| tool["tool"] == "exposure")
        .unwrap();
    assert_ne!(exposure["values"]["exposure"], 1.0, "the edit taken back");
}

/// At view an edit is refused, naming the level it needs, and changes nothing; the
/// photo's reading MCP tools answer, and a render is a PNG of the long edge asked, never
/// larger than the photo.
#[test]
fn view_refuses_an_edit_and_renders_a_png() {
    let Some(mut adapter) = adapter(Level::View) else {
        return;
    };
    assert_eq!(adapter.tools().len(), 4);
    let folder = tempfile::tempdir().unwrap();
    let path = photo(folder.path());
    let opened = call(&mut adapter, "open_photo", json!({ "path": path })).unwrap();
    let through = opened["through"].as_u64().unwrap();
    let refused = brighten(&mut adapter, 1.0, "Brighter", through).unwrap_err();
    assert!(refused.contains("--access edit"), "{refused}");
    assert!(!sidecar::path_for(&path).exists());
    let refused = call(&mut adapter, "undo", json!({})).unwrap_err();
    assert!(refused.contains("--access edit"), "{refused}");

    let long = opened["width"]
        .as_u64()
        .unwrap()
        .max(opened["height"].as_u64().unwrap());
    let Some(Ok(Reply::Image { png, json })) = adapter.call(
        "render",
        Some(json!({ "long_edge": 256 }).as_object().unwrap().clone()),
    ) else {
        panic!("a render");
    };
    // The PNG's signature, then its header's width and height, big-endian.
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let size = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    let (width, height) = (size(16), size(20));
    assert_eq!(
        (json["width"].as_u64(), json["height"].as_u64()),
        (Some(width.into()), Some(height.into()))
    );
    assert_eq!(u64::from(width.max(height)), long.min(256));
    let refused = call(&mut adapter, "render", json!({ "long_edge": 100 })).unwrap_err();
    assert!(refused.contains("256 to 2048"), "{refused}");
}

/// An edit whose `seen` is older than the photo's last change is refused, as are an
/// unknown tool or control, naming the nearest ids, and a value out of range, giving the
/// range; none of them changes the photo.
#[test]
fn a_stale_unknown_or_out_of_range_edit_is_refused() {
    let Some(mut adapter) = adapter(Level::Edit) else {
        return;
    };
    let no_photo = call(&mut adapter, "get_state", json!({})).unwrap_err();
    assert!(no_photo.contains("open_photo"), "{no_photo}");
    let folder = tempfile::tempdir().unwrap();
    let path = photo(folder.path());
    let through = open(&mut adapter, &path);
    brighten(&mut adapter, 1.0, "Brighter", through).unwrap();
    let stale = brighten(&mut adapter, 2.0, "Brighter still", through).unwrap_err();
    assert!(stale.starts_with("The photo has changed"), "{stale}");

    let write = |tool: &str, control: &str, value: Value| json!({ "writes": [{ "tool": tool, "control": control, "value": value }], "note": "A change" });
    let unknown = call(&mut adapter, "edit", write("exposre", "exposure", json!(1))).unwrap_err();
    assert!(unknown.contains("Did you mean exposure"), "{unknown}");
    let unknown = call(&mut adapter, "edit", write("exposure", "exposur", json!(1))).unwrap_err();
    assert!(unknown.contains("Did you mean exposure"), "{unknown}");
    let out = call(
        &mut adapter,
        "edit",
        write("exposure", "exposure", json!(100)),
    )
    .unwrap_err();
    assert!(out.contains("outside"), "{out}");
    let steps = history(&mut adapter);
    assert_eq!(steps[0]["note"], "Brighter", "nothing changed");
}

/// A render after an edit that leaves the image as it was, which the session renders no
/// new frame for, is the frame shown, at once.
#[test]
fn a_render_after_an_edit_that_changes_no_pixel_answers() {
    let Some(mut adapter) = adapter(Level::Edit) else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let path = photo(folder.path());
    let through = open(&mut adapter, &path);
    let render = |adapter: &mut Adapter| call(adapter, "render", json!({ "long_edge": 256 }));
    render(&mut adapter).unwrap();
    // Dynamic Range's AgX fit margin, which the edit's method, Sigmoid, never reads.
    let writes = json!([{ "tool": "dynamic_range", "control": "agx_fit_margin", "value": 20.0 }]);
    let edited = call(
        &mut adapter,
        "edit",
        json!({ "writes": writes, "note": "A margin", "seen": through }),
    )
    .unwrap();
    let started = std::time::Instant::now();
    let rendered = render(&mut adapter).unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(30));
    assert!(rendered["through"].as_u64() >= edited["through"].as_u64());
}

/// A render waits past a frame an operation's setup left pending for the exact frame its
/// job's end brings (decision 179): on a session whose operation defers its setup to a job
/// that takes half a second, the render answers only once the job has run.
#[test]
fn a_render_waits_for_an_operation_s_setup() {
    use apertrust_engine::session::testing::Deferring;

    let deferring = Deferring::new();
    deferring.taking(std::time::Duration::from_millis(500));
    let operations = deferring.among(apertrust_operations::OPERATIONS);
    let Some(mut adapter) = adapter_of(Level::View, operations, apertrust_tools::TOOLS) else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let path = photo(folder.path());
    open(&mut adapter, &path);
    call(&mut adapter, "render", json!({ "long_edge": 256 })).unwrap();
    assert_eq!(deferring.runs(), 1, "the render waited for the job");
}

/// A render's result and get_state's carry the open photo's notes as a result, never an
/// error: Lens correction's Lensfun method finding no camera in lensfun's database, which
/// renders the photo uncorrected, by the tool that binds it (decision 171).
#[test]
fn a_render_and_the_state_name_the_photo_s_notes() {
    use apertrust_tools::testing::{UNKNOWN_CAMERA_NOTE, UnknownCamera};

    let Some(mut adapter) = adapter_among(Level::View, &[&UnknownCamera]) else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let path = photo(folder.path());
    open(&mut adapter, &path);
    let render = |adapter: &mut Adapter| call(adapter, "render", json!({ "long_edge": 256 }));
    // Off, its operation renders nothing, so nothing is noted.
    assert_eq!(render(&mut adapter).unwrap()["notes"], json!([]));
    // On, as a person turns it on.
    let on = Command::Enable {
        tool: "unknown_camera".to_owned(),
        on: true,
    };
    adapter.headless.change(on).expect("turned on");
    let noted =
        json!([{ "tool": "unknown_camera", "kind": "warning", "text": UNKNOWN_CAMERA_NOTE }]);
    let rendered = render(&mut adapter).expect("a render, not an error");
    assert_eq!(rendered["notes"], noted, "{rendered}");
    let state = call(&mut adapter, "get_state", json!({})).unwrap();
    assert_eq!(state["notes"], noted, "{state}");
}
