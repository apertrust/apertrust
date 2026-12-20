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
//! system bars' and the display cutout's insets the window is drawn within ([`insets`]); what
//! Font size makes of the type sizes ([`font_sizes`]); the device's memory for the check at
//! start, read from `/proc/meminfo` with no JNI ([`total_memory`]); the app's no-backup folder, which holds the cache folder
//! ([`no_backup_folder`]); `ANDROID_ID`, which the machine id is worked out from
//! ([`android_id`]); and All files access, whether the app has it ([`files_access`]) and
//! the system's screen that allows it ([`ask_files_access`]); and the system's file and
//! folder pickers ([`pick`]), whose choice comes back as content URIs; and the storage
//! volumes Android reports, Import's cards and drives ([`storage_volumes`]); and the URI
//! another app asks the app to open, `ACTION_VIEW`'s, in the intent it starts with
//! ([`intent_viewed`]) or in a new one as it runs ([`on_viewed`]), and the path a content
//! provider gives one of its items ([`data_path`]).
//!
//! An intent the app starts goes through `ApertrustActivity.startForRust`, which starts it
//! on the activity's own thread ([`start`]); a picker's result and a new intent come back
//! through the activity's native methods `picked` and `newIntent`, given their Rust as the
//! app starts ([`receive_from_activity`]).

use std::path::PathBuf;
use std::sync::Mutex;

use android_activity::AndroidApp;
use jni::objects::{JObject, JString};
use jni::sys::jint;
use jni::{JValue, jni_sig, jni_str, native_method};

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
        let Some(intent) = activity_intent(env, &activity)? else {
            return Ok(None);
        };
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

/// The intent `activity` was started with, `getIntent()`; none where it has none.
fn activity_intent<'local>(
    env: &mut jni::Env<'local>,
    activity: &JObject<'_>,
) -> jni::errors::Result<Option<JObject<'local>>> {
    let intent = env
        .call_method(
            activity,
            jni_str!("getIntent"),
            jni_sig!("()Landroid/content/Intent;"),
            &[],
        )?
        .l()?;
    Ok((!intent.is_null()).then_some(intent))
}

/// The content resolver of `activity`, `getContentResolver()`.
fn content_resolver<'local>(
    env: &mut jni::Env<'local>,
    activity: &JObject<'_>,
) -> jni::errors::Result<JObject<'local>> {
    env.call_method(
        activity,
        jni_str!("getContentResolver"),
        jni_sig!("()Landroid/content/ContentResolver;"),
        &[],
    )?
    .l()
}

/// `Intent.ACTION_VIEW`: another app asks the app to open what the intent's data names.
const ACTION_VIEW: &str = "android.intent.action.VIEW";

/// `Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY`: the activity started again from the recent
/// apps, its intent the one the task first started with.
const LAUNCHED_FROM_HISTORY: i32 = 0x0010_0000;

/// The URI the activity's intent asks the app to open, `ACTION_VIEW`'s data, as text: what
/// another app opened with Apertrust as it started it. None for another intent, the
/// launcher's, and for one the activity is given again as it starts from the recent apps,
/// opened once already.
pub fn intent_viewed(app: &AndroidApp) -> Result<Option<String>, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let Some(intent) = activity_intent(env, &activity)? else {
            return Ok(None);
        };
        let flags = env
            .call_method(&intent, jni_str!("getFlags"), jni_sig!("()I"), &[])?
            .i()?;
        if flags & LAUNCHED_FROM_HISTORY != 0 {
            return Ok(None);
        }
        viewed(env, &intent)
    })
}

/// The URI `intent` asks the app to open, where it is `ACTION_VIEW` with data, as text.
fn viewed(env: &mut jni::Env<'_>, intent: &JObject<'_>) -> jni::errors::Result<Option<String>> {
    let action = env
        .call_method(
            intent,
            jni_str!("getAction"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let action = env.cast_local::<JString>(action)?;
    if action.is_null() || action.try_to_string(env)? != ACTION_VIEW {
        return Ok(None);
    }
    let uri = env
        .call_method(
            intent,
            jni_str!("getData"),
            jni_sig!("()Landroid/net/Uri;"),
            &[],
        )?
        .l()?;
    if uri.is_null() {
        return Ok(None);
    }
    uri_text(env, &uri).map(Some)
}

/// The path the content provider gives the item at `uri`, its `_data` column: where the file
/// is on the tablet's storage, a card or a drive, as MediaStore (`content://media/…`) and some
/// apps' providers give it. None where the provider gives none; an error where it refuses the
/// column, or the item.
pub fn data_path(app: &AndroidApp, uri: &str) -> Result<Option<String>, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let resolver = content_resolver(env, &activity)?;
        let text = env.new_string(uri)?;
        let uris = env.find_class(jni_str!("android/net/Uri"))?;
        let uri = env
            .call_static_method(
                &uris,
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&text)],
            )?
            .l()?;
        let column = env.new_string("_data")?;
        let strings = env.find_class(jni_str!("java/lang/String"))?;
        let projection = env.new_object_array(1, &strings, &column)?;
        let none = JObject::null();
        let cursor = env
            .call_method(
                &resolver,
                jni_str!("query"),
                jni_sig!(
                    "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"
                ),
                &[
                    JValue::Object(&uri),
                    JValue::Object(&projection),
                    JValue::Object(&none),
                    JValue::Object(&none),
                    JValue::Object(&none),
                ],
            )?
            .l()?;
        if cursor.is_null() {
            return Ok(None);
        }
        let path = first_string(env, &cursor, &column);
        env.call_method(&cursor, jni_str!("close"), jni_sig!("()V"), &[])?;
        path
    })
}

/// The first row's `column` of `cursor`, an `android.database.Cursor`, as text, looked up
/// by its name, so a provider that ignores the projection gives no other column; none for
/// no such column, no row or a null.
fn first_string(
    env: &mut jni::Env<'_>,
    cursor: &JObject<'_>,
    column: &JString<'_>,
) -> jni::errors::Result<Option<String>> {
    let index = env
        .call_method(
            cursor,
            jni_str!("getColumnIndex"),
            jni_sig!("(Ljava/lang/String;)I"),
            &[JValue::Object(column)],
        )?
        .i()?;
    if index < 0 {
        return Ok(None);
    }
    let first = env
        .call_method(cursor, jni_str!("moveToFirst"), jni_sig!("()Z"), &[])?
        .z()?;
    if !first {
        return Ok(None);
    }
    let text = env
        .call_method(
            cursor,
            jni_str!("getString"),
            jni_sig!("(I)Ljava/lang/String;"),
            &[JValue::Int(index)],
        )?
        .l()?;
    let text = env.cast_local::<JString>(text)?;
    if text.is_null() {
        return Ok(None);
    }
    text.try_to_string(env).map(Some)
}

/// What a URI another app asks the running app to open is handed to.
type Viewer = Box<dyn Fn(String) + Send>;

/// Who is handed the URIs of new intents, set by [`on_viewed`].
static VIEWER: Mutex<Option<Viewer>> = Mutex::new(None);

/// `view` is handed the URI each new intent asks the running app to open, `ACTION_VIEW`'s
/// data, as text, on the activity's thread as the intent arrives: another app opening a
/// file with Apertrust while it runs.
pub fn on_viewed(view: impl Fn(String) + Send + 'static) {
    *VIEWER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Box::new(view));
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

/// `TypedValue.COMPLEX_UNIT_SP`: a size in scaled pixels, which Font size scales.
const COMPLEX_UNIT_SP: i32 = 2;

/// What each of `sizes`, type sizes in sp, comes to in dp at the Font size the person has
/// chosen, in `sizes`' order: `TypedValue.applyDimension(COMPLEX_UNIT_SP, size, metrics)`
/// over the activity's display metrics, divided by their density. From Android 14 (API
/// level 34) it follows Android's non-linear font scaling, large text growing less than
/// small, and before it the linear `Configuration.fontScale` (decision 94). One call a size.
pub fn font_sizes(app: &AndroidApp, sizes: &[f32]) -> Result<Vec<f32>, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<Vec<f32>> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let resources = env
            .call_method(
                &*activity,
                jni_str!("getResources"),
                jni_sig!("()Landroid/content/res/Resources;"),
                &[],
            )?
            .l()?;
        let metrics = env
            .call_method(
                &resources,
                jni_str!("getDisplayMetrics"),
                jni_sig!("()Landroid/util/DisplayMetrics;"),
                &[],
            )?
            .l()?;
        let density = env
            .get_field(&metrics, jni_str!("density"), jni_sig!("F"))?
            .f()?;
        let typed_value = env.find_class(jni_str!("android/util/TypedValue"))?;
        let mut points = Vec::with_capacity(sizes.len());
        for &size in sizes {
            let pixels = env
                .call_static_method(
                    &typed_value,
                    jni_str!("applyDimension"),
                    jni_sig!("(IFLandroid/util/DisplayMetrics;)F"),
                    &[
                        JValue::Int(COMPLEX_UNIT_SP),
                        JValue::Float(size),
                        JValue::Object(&metrics),
                    ],
                )?
                .f()?;
            points.push(pixels / density);
        }
        Ok(points)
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
        let resolver = content_resolver(env, &activity)?;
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

/// The running user's primary shared storage, `Environment.getExternalStorageDirectory()`:
/// `/storage/emulated/<user>`, `/storage/emulated/0` for the device's first user.
pub fn primary_storage() -> Result<PathBuf, jni::errors::Error> {
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<PathBuf> {
        let environment = env.find_class(jni_str!("android/os/Environment"))?;
        let folder = env
            .call_static_method(
                &environment,
                jni_str!("getExternalStorageDirectory"),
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

/// The request code a picker's result comes back under.
const PICKED: i32 = 1;

/// `Activity.RESULT_OK`.
const RESULT_OK: i32 = -1;

/// One of the system's pickers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picker {
    /// The file picker, `ACTION_OPEN_DOCUMENT`, choosing one file or more of any type:
    /// raws' MIME types are not ones Android knows.
    Files,
    /// The folder picker, `ACTION_OPEN_DOCUMENT_TREE`.
    Folder,
}

/// What a picker's answer is handed to: the content URIs chosen, or none for a cancel.
type Answer = Box<dyn FnOnce(Option<Vec<String>>) + Send>;

/// The answer the picker open waits to be handed, taken by `picked`.
static ANSWER: Mutex<Option<Answer>> = Mutex::new(None);

/// The answer waiting, locked; a panic while it was held leaves nothing that matters.
fn answer() -> std::sync::MutexGuard<'static, Option<Answer>> {
    ANSWER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Opens `picker` over `app` and returns at once; `answer` is handed the content URIs
/// chosen, or none for a cancel, on the activity's thread once the person has chosen. One
/// picker at a time: asking again drops the answer of one not answered yet.
pub fn pick(
    app: &AndroidApp,
    picker: Picker,
    answered: impl FnOnce(Option<Vec<String>>) + Send + 'static,
) -> Result<(), jni::errors::Error> {
    *answer() = Some(Box::new(answered));
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    let started = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let action = match picker {
            Picker::Files => "android.intent.action.OPEN_DOCUMENT",
            Picker::Folder => "android.intent.action.OPEN_DOCUMENT_TREE",
        };
        let action = env.new_string(action)?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&action)],
        )?;
        if picker == Picker::Files {
            let openable = env.new_string("android.intent.category.OPENABLE")?;
            env.call_method(
                &intent,
                jni_str!("addCategory"),
                jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
                &[JValue::Object(&openable)],
            )?;
            let any = env.new_string("*/*")?;
            env.call_method(
                &intent,
                jni_str!("setType"),
                jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
                &[JValue::Object(&any)],
            )?;
            let multiple = env.new_string("android.intent.extra.ALLOW_MULTIPLE")?;
            env.call_method(
                &intent,
                jni_str!("putExtra"),
                jni_sig!("(Ljava/lang/String;Z)Landroid/content/Intent;"),
                &[JValue::Object(&multiple), JValue::Bool(true)],
            )?;
        }
        start(env, &activity, &intent, PICKED)
    });
    if started.is_err() {
        answer().take();
    }
    started
}

/// Gives `ApertrustActivity`'s native methods `picked` and `newIntent` their Rust, through
/// `RegisterNatives` on the activity's class, so the library exports no symbol for them.
/// Once, as the app starts, before any picker opens.
pub fn receive_from_activity(app: &AndroidApp) -> Result<(), jni::errors::Error> {
    #[expect(
        deprecated,
        reason = "the jni crate's ABI check, which `native_method!` writes, calls `fetch_update`"
    )]
    const PICKED_METHOD: jni::NativeMethod = native_method! {
        fn picked(request: jint, result: jint, data: android.content.Intent),
    };
    #[expect(
        deprecated,
        reason = "the jni crate's ABI check, which `native_method!` writes, calls `fetch_update`"
    )]
    const NEW_INTENT_METHOD: jni::NativeMethod = native_method! {
        fn new_intent(intent: android.content.Intent),
    };
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let class = env.get_object_class(&*activity)?;
        // SAFETY: `picked` and `newIntent` are instance methods, as their declarations say,
        // and `native_method!` checked each function against its signature.
        unsafe { env.register_native_methods(&class, &[PICKED_METHOD, NEW_INTENT_METHOD]) }
    })
}

/// `ApertrustActivity.picked`, called from its `onActivityResult` on the activity's
/// thread: hands the answer waiting the content URIs chosen, or none for a cancel. A
/// result with no answer waiting, the process having been ended and started again while
/// the picker was open, is dropped.
fn picked<'local>(
    env: &mut jni::Env<'local>,
    _this: JObject<'local>,
    request: jint,
    result: jint,
    data: JObject<'local>,
) -> jni::errors::Result<()> {
    if request != PICKED {
        return Ok(());
    }
    let Some(answered) = answer().take() else {
        return Ok(());
    };
    if result != RESULT_OK || data.is_null() {
        answered(None);
        return Ok(());
    }
    let uris = chosen(env, &data);
    answered(uris.ok());
    Ok(())
}

/// `ApertrustActivity.newIntent`, called from its `onNewIntent` on the activity's thread:
/// hands the URI a new intent asks the app to open to who [`on_viewed`] set. An intent that
/// asks for none is dropped, one that cannot be read too, with a warning, and one coming
/// before [`on_viewed`] is called, as the app starts.
fn new_intent<'local>(
    env: &mut jni::Env<'local>,
    _this: JObject<'local>,
    intent: JObject<'local>,
) -> jni::errors::Result<()> {
    if intent.is_null() {
        return Ok(());
    }
    let uri = viewed(env, &intent).unwrap_or_else(|e| {
        // Back in Java with nothing pending, so the activity never throws it.
        env.exception_clear();
        tracing::warn!(target: "control", "a new intent not read: {e}");
        None
    });
    let viewer = VIEWER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let (Some(uri), Some(view)) = (uri, viewer.as_ref()) {
        view(uri);
    }
    Ok(())
}

/// The content URIs `data`, a picker's result, holds: its clip data's, where it has one,
/// as several files chosen give, else its one URI.
fn chosen(env: &mut jni::Env<'_>, data: &JObject<'_>) -> jni::errors::Result<Vec<String>> {
    let clip = env
        .call_method(
            data,
            jni_str!("getClipData"),
            jni_sig!("()Landroid/content/ClipData;"),
            &[],
        )?
        .l()?;
    let mut uris = Vec::new();
    if !clip.is_null() {
        let count = env
            .call_method(&clip, jni_str!("getItemCount"), jni_sig!("()I"), &[])?
            .i()?;
        for i in 0..count {
            let item = env
                .call_method(
                    &clip,
                    jni_str!("getItemAt"),
                    jni_sig!("(I)Landroid/content/ClipData$Item;"),
                    &[JValue::Int(i)],
                )?
                .l()?;
            let uri = env
                .call_method(
                    &item,
                    jni_str!("getUri"),
                    jni_sig!("()Landroid/net/Uri;"),
                    &[],
                )?
                .l()?;
            if !uri.is_null() {
                uris.push(uri_text(env, &uri)?);
            }
        }
    }
    if uris.is_empty() {
        let uri = env
            .call_method(
                data,
                jni_str!("getData"),
                jni_sig!("()Landroid/net/Uri;"),
                &[],
            )?
            .l()?;
        if !uri.is_null() {
            uris.push(uri_text(env, &uri)?);
        }
    }
    Ok(uris)
}

/// `uri`, an `android.net.Uri`, as text.
fn uri_text(env: &mut jni::Env<'_>, uri: &JObject<'_>) -> jni::errors::Result<String> {
    let text = env
        .call_method(
            uri,
            jni_str!("toString"),
            jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    env.cast_local::<JString>(text)?.try_to_string(env)
}

/// A storage volume Android reports, `android.os.storage.StorageVolume`: the tablet's own
/// shared storage, a card or a USB drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageVolume {
    /// Where it is mounted, its directory.
    pub directory: PathBuf,
    /// Its name as Android shows it, `getDescription`: "SanDisk SD card".
    pub description: String,
    /// Whether it is removable, a card or a USB drive.
    pub removable: bool,
    /// Whether it is the tablet's own shared storage, the running user's `/storage/emulated/<user>`.
    pub primary: bool,
}

/// The storage volumes Android reports for `app`'s user, `StorageManager.getStorageVolumes()`,
/// each mounted one with its directory; one with no directory, not mounted, being checked
/// or ejected, is left out. Any thread may ask.
pub fn storage_volumes(app: &AndroidApp) -> Result<Vec<StorageVolume>, jni::errors::Error> {
    let activity = app.activity_as_ptr() as jni::sys::jobject;
    let vm = jni::JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> jni::errors::Result<Vec<StorageVolume>> {
        // SAFETY: as in `intent_args`.
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity)? };
        let name = env.new_string("storage")?;
        let manager = env
            .call_method(
                &*activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let list = env
            .call_method(
                &manager,
                jni_str!("getStorageVolumes"),
                jni_sig!("()Ljava/util/List;"),
                &[],
            )?
            .l()?;
        let count = env
            .call_method(&list, jni_str!("size"), jni_sig!("()I"), &[])?
            .i()?;
        let mut volumes = Vec::new();
        for i in 0..count {
            let volume = env
                .call_method(
                    &list,
                    jni_str!("get"),
                    jni_sig!("(I)Ljava/lang/Object;"),
                    &[JValue::Int(i)],
                )?
                .l()?;
            let file = env
                .call_method(
                    &volume,
                    jni_str!("getDirectory"),
                    jni_sig!("()Ljava/io/File;"),
                    &[],
                )?
                .l()?;
            if file.is_null() {
                continue;
            }
            let path = env
                .call_method(
                    &file,
                    jni_str!("getAbsolutePath"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            let path = env.cast_local::<JString>(path)?;
            let directory = PathBuf::from(path.try_to_string(env)?);
            let description = env
                .call_method(
                    &volume,
                    jni_str!("getDescription"),
                    jni_sig!("(Landroid/content/Context;)Ljava/lang/String;"),
                    &[JValue::Object(&activity)],
                )?
                .l()?;
            let description = env.cast_local::<JString>(description)?;
            let description = if description.is_null() {
                String::new()
            } else {
                description.try_to_string(env)?
            };
            let mut flag = |name| -> jni::errors::Result<bool> {
                env.call_method(&volume, name, jni_sig!("()Z"), &[])?.z()
            };
            volumes.push(StorageVolume {
                directory,
                description,
                removable: flag(jni_str!("isRemovable"))?,
                primary: flag(jni_str!("isPrimary"))?,
            });
        }
        Ok(volumes)
    })
}
