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

//! The public keys each channel's app trusts (decision 149), read once from
//! `data/update-keys.toml`, which is compiled in. The file is the one place the keys are
//! kept; `tools/update-key.sh` makes, retires and sets them, and docs/packaging.md, Update
//! keys, says how they are rotated.

use std::sync::LazyLock;

use serde::Deserialize;

use super::Channel;

/// The keys file, as it stands when the app is built.
const FILE: &str = include_str!("../../../../data/update-keys.toml");

/// The file's tables, one for each channel.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Keys {
    nightly: Trusted,
    release: Trusted,
}

/// One channel's keys.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Trusted {
    keys: Vec<String>,
}

static KEYS: LazyLock<Keys> = LazyLock::new(|| toml::from_str(FILE).unwrap_or_default());

impl Channel {
    /// The public keys this channel's app trusts, minisign's in base64, as
    /// `data/update-keys.toml` lists them: any one verifies a list. A file that could not
    /// be read gives none, which a test of the file prevents, so a check says it has no key
    /// to go by and never trusts another channel's.
    pub fn keys(self) -> &'static [String] {
        match self {
            Channel::Nightly => &KEYS.nightly.keys,
            Channel::Release => &KEYS.release.keys,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use minisign_verify::PublicKey;

    use super::*;

    const CHANNELS: [Channel; 2] = [Channel::Nightly, Channel::Release];

    /// The two algorithm bytes at the start of a key's binary form (minisign's `Ed` for
    /// Ed25519, `SL` for SLH-DSA), which its first four base64 digits hold.
    fn algorithm(key: &str) -> [u8; 2] {
        let digit = |c: u8| {
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
                .iter()
                .position(|&d| d == c)
                .expect("a base64 digit") as u32
        };
        let bytes = key.as_bytes();
        let bits = (digit(bytes[0]) << 18)
            | (digit(bytes[1]) << 12)
            | (digit(bytes[2]) << 6)
            | digit(bytes[3]);
        [(bits >> 16) as u8, (bits >> 8) as u8]
    }

    #[test]
    fn the_keys_file_is_read_and_holds_a_table_for_each_channel() {
        toml::from_str::<Keys>(FILE).expect("data/update-keys.toml is read");
    }

    #[test]
    fn every_trusted_key_is_a_minisign_public_key() {
        for channel in CHANNELS {
            for key in channel.keys() {
                PublicKey::from_base64(key)
                    .unwrap_or_else(|error| panic!("{channel:?}: {key:?}: {error}"));
            }
        }
    }

    #[test]
    fn every_trusted_key_is_slh_dsa() {
        for channel in CHANNELS {
            for key in channel.keys() {
                assert_eq!(
                    &algorithm(key),
                    b"SL",
                    "{channel:?}: {key:?} is not a minisign SLH-DSA key (they start `U0`)"
                );
            }
        }
    }

    #[test]
    fn each_channel_trusts_at_least_one_key() {
        for channel in CHANNELS {
            assert!(!channel.keys().is_empty(), "{channel:?} trusts no key");
        }
    }

    #[test]
    fn no_key_is_listed_twice_or_in_both_channels() {
        let mut seen = HashSet::new();
        for channel in CHANNELS {
            for key in channel.keys() {
                assert!(
                    seen.insert(key),
                    "{channel:?}: {key:?} is listed twice, or in both channels"
                );
            }
        }
    }
}
