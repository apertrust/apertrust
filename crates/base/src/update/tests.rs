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

//! The check on fixtures, never the network. `tests/fixtures/update/update.toml` and
//! `malformed.toml` were signed once with minisign 2.0, SLH-DSA as the channels' lists are, by a
//! test key pair made for them alone (`minisign -G -W -p test.pub -s test.key`, then
//! `minisign -S -s test.key -t "file:NAME test fixture" -m NAME -x NAME.minisig`); its
//! secret key was not kept, so no build ever trusts it. A fixture changed is signed again
//! with a new test key, its public key replacing [`TEST_KEY`].

use super::*;

/// The public key of the test key pair the fixtures are signed with.
const TEST_KEY: &str = "U0yLabOjZUsGfYQ8q1VfUdCH4PBnZPTlTQE68bYl7hpGfkS9nclqSvZ0";
/// Another test key pair's public key, which signed none of them: the other channel's.
const OTHER_KEY: &str = "U0wg+fv5KnlJHSrr0oitVXHZtVb/ILN8W+qFDfCElLoUP+n6M+O5NG49";

const LIST: &[u8] = include_bytes!("../../tests/fixtures/update/update.toml");
const SIGNATURE: &[u8] = include_bytes!("../../tests/fixtures/update/update.toml.minisig");
const MALFORMED: &[u8] = include_bytes!("../../tests/fixtures/update/malformed.toml");
const MALFORMED_SIGNATURE: &[u8] =
    include_bytes!("../../tests/fixtures/update/malformed.toml.minisig");

const MACOS: &str = "https://github.com/apertrust/apertrust/releases/download/release-0.2.0/Apertrust-0.2.0-macos-aarch64.app.tar.gz";
const WINDOWS: &str = "https://github.com/apertrust/apertrust/releases/download/release-0.2.0/Apertrust-0.2.0-windows-x86_64-setup.exe";

/// What a check ends with.
#[derive(Debug, PartialEq, Eq)]
enum Expected {
    /// 0.2.0, with this package's URL, or none.
    Offered(Option<String>),
    Nothing,
    Signature,
    List,
    Key,
    Version,
}

/// A row of the signature's cases: its name, the list, its signature, the keys trusted and
/// what it ends with.
type Signed<'a> = (&'a str, &'a [u8], &'a [u8], &'a [&'a str], Expected);

/// What `offered` ends with for these files, keys and install.
fn outcome(list: &[u8], signature: &[u8], keys: &[&str], install: &Install) -> Expected {
    match offered(list, signature, keys, install) {
        Ok(Some(update)) => {
            assert_eq!(update.version, "0.2.0");
            Expected::Offered(update.package.map(|package| package.url))
        }
        Ok(None) => Expected::Nothing,
        Err(Error::Signature { .. }) => Expected::Signature,
        Err(Error::List { .. }) => Expected::List,
        Err(Error::Key { .. }) => Expected::Key,
        Err(Error::Version { .. }) => Expected::Version,
        Err(error @ Error::Download(_)) => panic!("{error}"),
    }
}

/// Each case a row: the signed list's 0.2.0 against the running version, and this
/// install's package by its kind and architecture.
#[test]
fn a_signed_list_offers_a_newer_version_with_this_install_s_package() {
    let mac = ("app", "aarch64");
    let offered_with = |url: &str| Expected::Offered(Some(url.to_owned()));
    let cases = [
        ("a newer release", "0.1.0", mac, offered_with(MACOS)),
        (
            "a nightly build before it",
            "0.1.0+57~g1a2b3c4",
            mac,
            offered_with(MACOS),
        ),
        (
            "its own beta",
            "0.2.0b+3~g1a2b3c4",
            mac,
            offered_with(MACOS),
        ),
        ("the same version", "0.2.0", mac, Expected::Nothing),
        (
            "the same version with changes",
            "0.2.0-dirty",
            mac,
            Expected::Nothing,
        ),
        (
            "an older list than a build after it",
            "0.2.0+1~g1a2b3c4",
            mac,
            Expected::Nothing,
        ),
        (
            "an older list than a later release",
            "0.10.0",
            mac,
            Expected::Nothing,
        ),
        (
            "this install's architecture",
            "0.1.0",
            ("nsis", "x86_64"),
            offered_with(WINDOWS),
        ),
        (
            "no package for this kind",
            "0.1.0",
            ("appimage", "x86_64"),
            Expected::Offered(None),
        ),
        (
            "no package for this architecture",
            "0.1.0",
            ("app", "x86_64"),
            Expected::Offered(None),
        ),
        (
            "a packager's own running version",
            "0.1-distro",
            mac,
            Expected::Version,
        ),
    ];
    for (name, version, (kind, arch), expected) in cases {
        let install = Install {
            version,
            kind,
            arch,
        };
        let got = outcome(LIST, SIGNATURE, &[TEST_KEY], &install);
        assert_eq!(got, expected, "{name}");
    }
}

/// Each case a row: the files as they arrived and the keys trusted, for a build the list
/// is newer than.
#[test]
fn a_list_is_used_only_signed_by_a_trusted_key() {
    let tampered = String::from_utf8(LIST.to_vec())
        .unwrap()
        .replace("98765432", "98765433")
        .into_bytes();
    let not_minisign: &[u8] = b"untrusted comment: nothing\nnot base64\n";
    let cases: [Signed; 8] = [
        (
            "a key replaced, its successor trusted first",
            LIST,
            SIGNATURE,
            &[OTHER_KEY, TEST_KEY],
            Expected::Offered(Some(MACOS.to_owned())),
        ),
        (
            "a list changed after it was signed",
            &tampered,
            SIGNATURE,
            &[TEST_KEY],
            Expected::Signature,
        ),
        (
            "the other channel's key",
            LIST,
            SIGNATURE,
            &[OTHER_KEY],
            Expected::Signature,
        ),
        ("no key trusted", LIST, SIGNATURE, &[], Expected::Signature),
        (
            "a signature that is not minisign's",
            LIST,
            not_minisign,
            &[TEST_KEY],
            Expected::Signature,
        ),
        (
            "another list's signature",
            LIST,
            MALFORMED_SIGNATURE,
            &[TEST_KEY],
            Expected::Signature,
        ),
        (
            "a trusted key that is not minisign's",
            LIST,
            SIGNATURE,
            &["RWnot-a-key"],
            Expected::Key,
        ),
        (
            "a malformed list, signed",
            MALFORMED,
            MALFORMED_SIGNATURE,
            &[TEST_KEY],
            Expected::List,
        ),
    ];
    let install = Install {
        version: "0.1.0",
        kind: "app",
        arch: "aarch64",
    };
    for (name, list, signature, keys, expected) in cases {
        assert_eq!(outcome(list, signature, keys, &install), expected, "{name}");
    }
}

/// Every field of the list reaches the offer, the package as the downloader pins it.
#[test]
fn an_offer_holds_the_list_s_links_and_pin() {
    let install = Install {
        version: "0.1.0",
        kind: "nsis",
        arch: "x86_64",
    };
    let update = offered(LIST, SIGNATURE, &[TEST_KEY], &install)
        .unwrap()
        .unwrap();
    assert_eq!(
        update.notes,
        "https://github.com/apertrust/apertrust/releases/tag/release-0.2.0"
    );
    assert_eq!(update.download_page, "https://apertrust.org/download/");
    let package = update.package.unwrap();
    assert_eq!(
        package.pinned(),
        Pinned {
            url: WINDOWS,
            size: 98_765_432,
            sha256: "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90",
        }
    );
}

/// A list that is not the format is refused, whatever its signature.
#[test]
fn a_malformed_list_is_refused() {
    let lists: &[(&str, &[u8])] = &[
        ("not text", b"version = \"0.2.0\xff\""),
        ("not TOML", b"version = 0.2.0\n"),
        ("no version", b"notes = \"n\"\ndownload_page = \"d\"\n"),
        (
            "a version that is no string",
            b"version = 2\nnotes = \"n\"\ndownload_page = \"d\"\n",
        ),
        (
            "a version not decision 44's",
            b"version = \"latest\"\nnotes = \"n\"\ndownload_page = \"d\"\n",
        ),
        (
            "a package without its SHA-256",
            b"version = \"0.2.0\"\nnotes = \"n\"\ndownload_page = \"d\"\n\
              [packages.app.aarch64]\nurl = \"u\"\nsize = 1\n",
        ),
        (
            "a negative size",
            b"version = \"0.2.0\"\nnotes = \"n\"\ndownload_page = \"d\"\n\
              [packages.app.aarch64]\nurl = \"u\"\nsize = -1\nsha256 = \"s\"\n",
        ),
    ];
    for (name, list) in lists {
        assert!(
            matches!(List::read(list), Err(Error::List { .. })),
            "{name}"
        );
    }
    // The fields read, and one the list does not know ignored.
    let (list, _) =
        List::read(b"version = \"0.2.0\"\nnotes = \"n\"\ndownload_page = \"d\"\nlater = true\n")
            .unwrap();
    assert!(list.packages.is_empty());
}

/// Decision 44's versions sort as their stages and builds come: each before the next.
#[test]
fn versions_sort_as_releases_stages_and_builds() {
    let ordered = [
        "0.0.0",
        "0.0.0+1~g1a2b3c4",
        "0.0.0+9~g1a2b3c4",
        "0.0.0+400~g1a2b3c4",
        "0.1.0a",
        "0.1.0a+3~g1a2b3c4",
        "0.1.0b",
        "0.1.0b+12~g1a2b3c4",
        "0.1.0",
        "0.1.0+1~g1a2b3c4",
        "0.1.0+10~g1a2b3c4",
        "0.1.1a",
        "0.1.1",
        "0.2.0",
        "0.10.0",
        "1.0.0",
    ];
    let parsed: Vec<Version> = ordered
        .iter()
        .map(|version| Version::parse(version).unwrap_or_else(|| panic!("{version}")))
        .collect();
    for (pair, versions) in parsed.windows(2).zip(ordered.windows(2)) {
        assert!(pair[0] < pair[1], "{} before {}", versions[0], versions[1]);
    }
    // The hash and changes count for nothing.
    for same in ["0.1.0+5~gffffff0", "0.1.0+5~g1a2b3c4-dirty"] {
        assert_eq!(Version::parse(same), Version::parse("0.1.0+5~g1a2b3c4"));
    }
    assert_eq!(Version::parse("0.1.0-dirty"), Version::parse("0.1.0"));
}

/// Only decision 44's versions are read: no other suffix, nor a version of Linux's
/// packages, nor a packager's own.
#[test]
fn other_versions_are_not_read() {
    for version in [
        "",
        "0.1",
        "0.1.0.0",
        "v0.1.0",
        " 0.1.0",
        "0.1.0c",
        "0.1.0a1",
        "0.1.0ab",
        "0.1.0-beta.1",
        "0.1.0~a",
        "0.1.0+5",
        "0.1.0+5~1a2b3c4",
        "0.1.0+5~g",
        "0.1.0+5~gxyz",
        "0.1.0+x~g1a2b3c4",
        "0.1.-1",
        "latest",
    ] {
        assert_eq!(Version::parse(version), None, "{version:?}");
    }
}
