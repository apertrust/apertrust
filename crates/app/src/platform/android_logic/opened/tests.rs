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

use super::*;

/// The first user's primary shared storage.
const FIRST: &str = "/storage/emulated/0";

fn path(path: &str) -> Option<Viewed> {
    Some(Viewed::Path(PathBuf::from(path)))
}

fn asked(uri: &str) -> Option<Viewed> {
    Some(Viewed::Asked(uri.to_owned()))
}

/// A file URI, as `adb shell am start -d` gives one, is its path, decoded; the external
/// storage provider's documents are the paths a picker's are, on the tablet, a card or a
/// drive; the downloads provider's `raw:` id is its path.
#[test]
fn file_uris_and_documents_with_a_path_map_to_it() {
    let cases = [
        (
            "file:///storage/emulated/0/Download/apertrust-test/DSC00087.ARW",
            "/storage/emulated/0/Download/apertrust-test/DSC00087.ARW",
        ),
        (
            "file:///sdcard/Download/My%20photos/Krak%C3%B3w.NEF",
            "/sdcard/Download/My photos/Kraków.NEF",
        ),
        (
            "content://com.android.externalstorage.documents/document/primary%3ADownload%2Fapertrust-test%2FDSC00087.ARW",
            "/storage/emulated/0/Download/apertrust-test/DSC00087.ARW",
        ),
        (
            "content://com.android.externalstorage.documents/document/1234-ABCD%3ADCIM%2F100CANON%2FIMG_0001.CR3",
            "/storage/1234-ABCD/DCIM/100CANON/IMG_0001.CR3",
        ),
        (
            "content://com.android.providers.downloads.documents/document/raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2Fa.NEF",
            "/storage/emulated/0/Download/a.NEF",
        ),
    ];
    for (uri, wanted) in cases {
        assert_eq!(viewed(uri, Path::new(FIRST)), path(wanted), "{uri}");
    }
}

/// A MediaStore item, or another app's, is asked of its provider as it is; a media
/// document, and a downloads document that is a MediaStore file, as the MediaStore item it
/// stands for.
#[test]
fn other_providers_and_the_documents_standing_for_a_media_item_are_asked() {
    let cases = [
        (
            "content://media/external/images/media/351",
            "content://media/external/images/media/351",
        ),
        (
            "content://media/external_primary/file/348",
            "content://media/external_primary/file/348",
        ),
        (
            "content://com.google.android.apps.nbu.files.provider/2/351",
            "content://com.google.android.apps.nbu.files.provider/2/351",
        ),
        (
            "content://com.google.android.apps.docs.storage/document/acc%3D1%3Bdoc%3D9",
            "content://com.google.android.apps.docs.storage/document/acc%3D1%3Bdoc%3D9",
        ),
        (
            "content://com.android.providers.media.documents/document/image%3A351",
            "content://media/external/images/media/351",
        ),
        (
            "content://com.android.providers.media.documents/document/video%3A7",
            "content://media/external/video/media/7",
        ),
        (
            "content://com.android.providers.media.documents/document/document%3A348",
            "content://media/external/file/348",
        ),
        (
            "content://com.android.providers.downloads.documents/document/msf%3A348",
            "content://media/external/file/348",
        ),
    ];
    for (uri, wanted) in cases {
        assert_eq!(viewed(uri, Path::new(FIRST)), asked(wanted), "{uri}");
    }
}

/// A path outside the person's storage is refused, the app's own folders among them, or
/// one that climbs out of it; and an id of the providers the app reads that names no file,
/// or a URI that is no file's.
#[test]
fn paths_outside_the_persons_storage_and_ids_naming_no_file_are_refused() {
    let refused = [
        "file:///data/user/0/org.apertrust.Apertrust/files/settings.toml",
        "file:///storage/emulated/0/Download/../../../data/x.NEF",
        "file://storage/emulated/0/a.NEF",
        "file:///storage/emulated/0/D%ZZ.NEF",
        "content://com.android.providers.downloads.documents/document/raw%3A%2Fdata%2Fa.NEF",
        "content://com.android.providers.downloads.documents/document/1234",
        "content://com.android.providers.downloads.documents/document/msf%3A",
        "content://com.android.providers.media.documents/document/image%3A12a",
        "content://com.android.providers.media.documents/document/audio%3A7",
        "content://com.android.providers.media.documents/root/images_root",
        "content://com.android.externalstorage.documents/document/primary%3A..%2Fa.NEF",
        "content://com.android.externalstorage.documents/root/primary",
        "content:///a.NEF",
        "https://apertrust.org/a.NEF",
    ];
    for uri in refused {
        assert_eq!(viewed(uri, Path::new(FIRST)), None, "{uri}");
    }
}

/// The path a provider gives is taken only on the person's storage.
#[test]
fn a_providers_path_is_taken_only_on_the_persons_storage() {
    assert_eq!(
        shared("/storage/emulated/0/DCIM/a.CR3"),
        Some(PathBuf::from("/storage/emulated/0/DCIM/a.CR3"))
    );
    assert_eq!(
        shared("/storage/1234-ABCD/a.CR3"),
        Some(PathBuf::from("/storage/1234-ABCD/a.CR3"))
    );
    for path in [
        "storage/emulated/0/a.CR3",
        "/data/media/0/a.CR3",
        "/storage/emulated/0/../../data/a.CR3",
        "",
    ] {
        assert_eq!(shared(path), None, "{path}");
    }
}
