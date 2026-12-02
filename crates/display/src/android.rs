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

//! Android's platform calls (decision 122), through JNI on the activity android-activity
//! hands the app: the intent's `args` extra, the app's command line ([`intent_args`]); the
//! system bars' and the display cutout's insets the window is drawn within ([`insets`]); the
//! device's memory for the check at start ([`total_memory`]); the app's no-backup folder,
//! which holds the cache folder ([`no_backup_folder`]); `ANDROID_ID`, which the machine
//! id is worked out from ([`android_id`]); and All files access, whether the app has it
//! ([`files_access`]) and the system's screen that allows it ([`ask_files_access`]).
//!
//! An intent the app starts goes through `ApertrustActivity.startForRust`, which starts it
//! on the activity's own thread ([`start`]).

use std::path::PathBuf;

use android_activity::AndroidApp;
use jni::objects::{JObject, JString};
use jni::{JValue, jni_sig, jni_str};

/// The extra of the activity's intent read as the app's command line:
/// `adb shell am start -n org.apertrust.Apertrust/.ApertrustActivity --es args "-d perf"`.
const ARGS: &str = "args";

/// The intent's `args` extra of `app`'s activity, if it has one: the command line the app
/// starts with, since an activity has none.
pub fn intent_args(app: &AndroidApp) -> Result<Option<String>, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    // android-activity sets the virtual machine up before `android_main` runs.
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        // SAFETY: the activity is a global reference android-activity keeps while `app`
        // lives, and the cast is a borrow that never deletes it.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let intent = env
            .call_method(
                &*activity,
                jni_str!("getIntent"),
                jni_sig!("()Landroid/content/Intent;"),
                &[],
            )?
            .l()?;
        if intent.is_null() {
            return Ok(None);
        }
        let name = env.new_string(ARGS)?;
        let extra = env
            .call_method(
                &intent,
                jni_str!("getStringExtra"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let extra = env.cast_local::<JString>(extra)?;
        if extra.is_null() {
            return Ok(None);
        }
        extra.try_to_string(env).map(Some)
    })
}

/// What covers the window at each edge, in pixels: the status and navigation bars and the
/// display cutout, which the window draws under edge to edge, as Android 15 and later have
/// every app do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Insets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The insets of `app`'s window now, from the window manager's metrics, which any thread may
/// read: `WindowInsets.getInsets(systemBars() | displayCutout())`.
pub fn insets(app: &AndroidApp) -> Result<Insets, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<Insets> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let manager = env
            .call_method(
                &*activity,
                jni_str!("getWindowManager"),
                jni_sig!("()Landroid/view/WindowManager;"),
                &[],
            )?
            .l()?;
        let metrics = env
            .call_method(
                &manager,
                jni_str!("getCurrentWindowMetrics"),
                jni_sig!("()Landroid/view/WindowMetrics;"),
                &[],
            )?
            .l()?;
        let window_insets = env
            .call_method(
                &metrics,
                jni_str!("getWindowInsets"),
                jni_sig!("()Landroid/view/WindowInsets;"),
                &[],
            )?
            .l()?;
        let kinds = env.find_class(jni_str!("android/view/WindowInsets$Type"))?;
        let mut kind = |name| -> jni::errors::Result<i32> {
            env.call_static_method(&kinds, name, jni_sig!("()I"), &[])?
                .i()
        };
        let types = kind(jni_str!("systemBars"))? | kind(jni_str!("displayCutout"))?;
        let insets = env
            .call_method(
                &window_insets,
                jni_str!("getInsets"),
                jni_sig!("(I)Landroid/graphics/Insets;"),
                &[JValue::Int(types)],
            )?
            .l()?;
        let mut edge =
            |name| -> jni::errors::Result<i32> { env.get_field(&insets, name, jni_sig!("I"))?.i() };
        Ok(Insets {
            left: edge(jni_str!("left"))?,
            top: edge(jni_str!("top"))?,
            right: edge(jni_str!("right"))?,
            bottom: edge(jni_str!("bottom"))?,
        })
    })
}

/// The device's memory, in bytes, as `ActivityManager.MemoryInfo.totalMem` gives it: the
/// kernel's `MemTotal`, which Android reads for it, read here from `/proc/meminfo` with no
/// JNI. None where it cannot be read.
pub fn total_memory() -> Option<u64> {
    crate::meminfo::mem_total(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// The app's no-backup folder, `Context.getNoBackupFilesDir()`
/// (`/data/user/0/<app id>/no_backup`): the app's own, which Android neither backs up nor
/// clears as storage runs low, as it does its cache folder.
pub fn no_backup_folder(app: &AndroidApp) -> Result<PathBuf, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<PathBuf> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let folder = env
            .call_method(
                &*activity,
                jni_str!("getNoBackupFilesDir"),
                jni_sig!("()Ljava/io/File;"),
                &[],
            )?
            .l()?;
        let path = env
            .call_method(
                &folder,
                jni_str!("getAbsolutePath"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let path = env.cast_local::<JString>(path)?;
        Ok(PathBuf::from(path.try_to_string(env)?))
    })
}

/// The device's `ANDROID_ID`, `Settings.Secure.getString(resolver, "android_id")`: since
/// Android 8 a 64-bit number in hex, one for each app signing key, user and device, which a
/// factory reset changes. None where the system gives none. Never to be stored or shown: the
/// machine id is a hash of it (decision 122).
pub fn android_id(app: &AndroidApp) -> Result<Option<String>, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let resolver = env
            .call_method(
                &*activity,
                jni_str!("getContentResolver"),
                jni_sig!("()Landroid/content/ContentResolver;"),
                &[],
            )?
            .l()?;
        let secure = env.find_class(jni_str!("android/provider/Settings$Secure"))?;
        let name = env.new_string("android_id")?;
        let id = env
            .call_static_method(
                &secure,
                jni_str!("getString"),
                jni_sig!("(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&resolver), JValue::Object(&name)],
            )?
            .l()?;
        let id = env.cast_local::<JString>(id)?;
        if id.is_null() {
            return Ok(None);
        }
        id.try_to_string(env).map(Some)
    })
}

/// Whether the app has All files access, `Environment.isExternalStorageManager()`:
/// `MANAGE_EXTERNAL_STORAGE` allowed in the system's settings, so the person's folders are
/// read and written by path (decision 122).
pub fn files_access() -> Result<bool, jni::errors::Error> {
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
        let environment = env.find_class(jni_str!("android/os/Environment"))?;
        env.call_static_method(
            &environment,
            jni_str!("isExternalStorageManager"),
            jni_sig!("()Z"),
            &[],
        )?
        .z()
    })
}

/// Opens the system's screen where the person allows `app` All files access,
/// `Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` for the app's package, over the
/// app; the app reads [`files_access`] again as it comes back.
pub fn ask_files_access(app: &AndroidApp) -> Result<(), jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let package = env
            .call_method(
                &*activity,
                jni_str!("getPackageName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let package = env.cast_local::<JString>(package)?.try_to_string(env)?;
        let text = env.new_string(format!("package:{package}"))?;
        let uris = env.find_class(jni_str!("android/net/Uri"))?;
        let uri = env
            .call_static_method(
                &uris,
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&text)],
            )?
            .l()?;
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        start(env, &activity, &intent, NO_RESULT)
    })
}

/// The request code of an intent whose result nobody reads.
const NO_RESULT: i32 = -1;

/// Starts `intent` from `activity` through `ApertrustActivity.startForRust`, on the
/// activity's own thread, as `startActivityForResult` wants: its result comes back under
/// `request`, or none with [`NO_RESULT`].
fn start(
    env: &mut jni::Env<'_>,
    activity: &JObject<'_>,
    intent: &JObject<'_>,
    request: i32,
) -> jni::errors::Result<()> {
    env.call_method(
        activity,
        jni_str!("startForRust"),
        jni_sig!("(Landroid/content/Intent;I)V"),
        &[JValue::Object(intent), JValue::Int(request)],
    )?;
    Ok(())
}
