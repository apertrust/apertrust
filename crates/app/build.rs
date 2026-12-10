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

//! Generates the app's settings from the settings schema, `data/settings.schema.toml`,
//! as typed statics in `OUT_DIR/settings.rs`, which `src/settings.rs` includes as its
//! `registry` (decision 43). The generator embeds the schema, so a change to it reruns
//! this script; one it refuses fails the build, naming the line.
//!
//! It reads Apertrust's version and the versions the startup banner names, for
//! `apertrust_base::program!()` (decision 44): in the binary's own build, so that a
//! commit rebuilds the binaries and no library.
//!
//! On macOS, it also embeds `assets/macos/Info.plist` in the app's binary, in the section
//! macOS reads a binary's information from when it runs without a bundle
//! (`__TEXT,__info_plist`). It names the app Apertrust in the menu bar: run with
//! `cargo run`, macOS would otherwise title the app menu with the binary's name,
//! "apertrust". The Dock and the app switcher take the binary's name all the same, from
//! LaunchServices, until the app is packaged with the bundle's own Info.plist,
//! `packaging/macos/Info.plist`, whose keys agree with these (`tests/packaging.rs`).
//!
//! On Windows, it compiles the executable's resources with the SDK's resource compiler,
//! through winresource: the app icon, `assets/icons/apertrust.ico`, or Apertrust Nightly's,
//! `apertrust-nightly.ico`, in a development build, which Explorer, the taskbar and the
//! installer's shortcuts show; the edit's document icon,
//! `assets/icons/apertrust-apxmp.ico`, as icon resource 2, which the installer's ProgID for
//! `.apxmp` names as `apertrust.exe,-2`; and the version resource, the build's version as
//! File Explorer's Details tab and the installer read it (docs/packaging.md).

use std::env;
use std::path::Path;

fn main() {
    apertrust_base::settings::codegen::build("app");
    let version = apertrust_base::build::version();

    // Compiled on every machine, so clippy checks it anywhere; run on Windows alone,
    // where the SDK's rc.exe is.
    if cfg!(windows) && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resources(&version);
    }

    let plist = Path::new("assets/macos/Info.plist");
    println!("cargo:rerun-if-changed={}", plist.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let manifest = env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
        let plist = Path::new(&manifest).join(plist);
        println!(
            "cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}",
            plist.display()
        );
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        android_library();
    }
}

/// On Android the app is the library GameActivity loads, `libapertrust.so`, which
/// android-activity's glue starts at `android_main` (decision 122). Cargo builds no
/// `cdylib` from a binary's crate, and the app has no library's, so the binary is linked as
/// a shared object instead, exporting only what the activity looks up by name:
/// GameActivity's entry, its JNI methods and `JNI_OnLoad`. The rest stays local, so calls
/// inside it are direct and what nothing reaches is dropped. Clang leaves out the `-pie`
/// rustc gives an executable, which it says it ignores. Its pages are 16 KB, which Android
/// 15's devices may use. The arguments are the binary's alone: the crate's tests, built for
/// Android only by clippy, which links nothing, stay an executable. Decision 122 has the
/// entry move to a crate of its own once the app is a library, and this go.
fn android_library() {
    let out = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let script = Path::new(&out).join("android-exports.map");
    let exports = "{\n  global:\n    GameActivity_onCreate;\n    \
                   Java_com_google_androidgamesdk_*;\n    JNI_OnLoad;\n  local: *;\n};\n";
    std::fs::write(&script, exports).expect("OUT_DIR is writable");
    for arg in [
        "-shared".to_owned(),
        "-Wl,-soname,libapertrust.so".to_owned(),
        "-Wl,-z,max-page-size=16384".to_owned(),
        format!("-Wl,--version-script={}", script.display()),
        "-Wno-unused-command-line-argument".to_owned(),
    ] {
        println!("cargo:rustc-link-arg-bins={arg}");
    }
}

/// The icons and the version resource of `apertrust.exe`: the app's icon 1, the first,
/// which Explorer shows for the executable, and the edit's 2; the version's four numbers
/// the release's and the count of commits, its strings the full version, as the banner
/// gives it, and the name and the icon of Apertrust Nightly for a development build.
fn windows_resources(version: &apertrust_base::build::Version) {
    let icon = if version.dev {
        "assets/icons/apertrust-nightly.ico"
    } else {
        "assets/icons/apertrust.ico"
    };
    let edit = "assets/icons/apertrust-apxmp.ico";
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-changed={edit}");
    let [x, y, z, build] = version.numbers().map(u64::from);
    let numbers = x << 48 | y << 32 | z << 16 | build;
    let name = if version.dev {
        "Apertrust Nightly"
    } else {
        "Apertrust"
    };
    let mut resources = winresource::WindowsResource::new();
    resources
        .set_icon(icon)
        .set_icon_with_id(edit, "2")
        .set("ProductName", name)
        .set("FileDescription", name)
        .set("CompanyName", "Apertrust developers")
        .set("LegalCopyright", "Copyright (C) 2026 Apertrust developers")
        .set("InternalName", "apertrust")
        .set("OriginalFilename", "apertrust.exe")
        .set("ProductVersion", &version.full)
        .set("FileVersion", &version.full)
        .set_version_info(winresource::VersionInfo::PRODUCTVERSION, numbers)
        .set_version_info(winresource::VersionInfo::FILEVERSION, numbers);
    if let Err(failed) = resources.compile() {
        panic!("the Windows resources (the SDK's rc.exe): {failed}");
    }
}
