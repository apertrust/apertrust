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

//! darktable's parameters as its history stores them, which an operation decodes into
//! its schema's values through [`Operation::darktable_params`](crate::Operation::darktable_params)
//! (decision 51).

/// A darktable module's parameters as its history entry stores them: the version of its
/// params struct, darktable's `modversion`, and the struct's bytes, little-endian.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DarktableParams {
    pub version: u32,
    pub bytes: Vec<u8>,
}

impl DarktableParams {
    /// The struct's `N` fields of `operation`'s parameters, each four bytes, little-endian,
    /// as darktable stores its `float`, `int` and `gboolean` fields; bytes of another size
    /// are refused with [`DarktableParamsError::Size`].
    pub fn words<const N: usize>(
        &self,
        operation: &'static str,
    ) -> Result<[u32; N], DarktableParamsError> {
        let (words, rest) = self.bytes.as_chunks::<4>();
        if words.len() != N || !rest.is_empty() {
            return Err(DarktableParamsError::Size {
                operation,
                version: self.version,
                expected: N * 4,
                actual: self.bytes.len(),
            });
        }
        Ok(std::array::from_fn(|index| {
            u32::from_le_bytes(words[index])
        }))
    }
}

/// Why an operation cannot read darktable's parameters.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DarktableParamsError {
    /// The operation reads no darktable parameters.
    #[error("{operation}: no decoder of darktable's parameters")]
    NoDecoder { operation: &'static str },
    /// A version its decoder does not read, as darktable's `legacy_params` refuses one, or
    /// a newer darktable's.
    #[error("{operation}: darktable's parameters version {version} have no decoder")]
    Version {
        operation: &'static str,
        version: u32,
    },
    /// Bytes of another size than the version's struct.
    #[error(
        "{operation}: darktable's parameters version {version} are {actual} bytes, expected {expected}"
    )]
    Size {
        operation: &'static str,
        version: u32,
        expected: usize,
        actual: usize,
    },
    /// A value whose processing is not ported, or one the operation's tool fixes at
    /// another value, as colour calibration's colourfulness of versions 1 and 2: the
    /// import leaves the whole module out, naming `what` (decision 51).
    #[error(
        "{operation}: darktable's parameters version {version} hold {what}, which is not ported"
    )]
    NotPorted {
        operation: &'static str,
        version: u32,
        what: &'static str,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Domain, ImageContext, ImageDesc, Kernel, Manifest, Operation, ParamValues, PrepareError,
        Prepared, Schema, Slot, Stage,
    };

    /// An operation that declares nothing beyond what every one must.
    struct Bare;

    static MANIFEST: Manifest = Manifest {
        id: "bare",
        version: 1,
        slot: Slot {
            stage: Stage::WorkingSpace,
            order: 1.0,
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
        notes: &[],
    };

    static SCHEMA: Schema = Schema {
        version: 1,
        params: &[],
    };

    static KERNEL: Kernel = Kernel {
        name: "bare",
        wgsl: "",
        derivatives: false,
    };

    impl Operation for Bare {
        fn manifest(&self) -> &'static Manifest {
            &MANIFEST
        }

        fn schema(&self) -> &'static Schema {
            &SCHEMA
        }

        fn kernel(&self) -> &'static Kernel {
            &KERNEL
        }

        fn prepare(
            &self,
            _params: &ParamValues,
            _image: &ImageContext,
            input: &ImageDesc,
        ) -> Result<Prepared, PrepareError> {
            Ok(Prepared::per_pixel(input, Vec::new(), Vec::new()))
        }
    }

    #[test]
    fn an_operation_without_a_decoder_says_so() {
        let params = DarktableParams {
            version: 1,
            bytes: vec![0; 4],
        };
        assert_eq!(
            Bare.darktable_params(&params),
            Err(DarktableParamsError::NoDecoder { operation: "bare" })
        );
    }

    #[test]
    fn a_value_not_ported_names_what_and_where() {
        let error = DarktableParamsError::NotPorted {
            operation: "channelmixerrgb",
            version: 2,
            what: "the colourfulness of versions 1 and 2",
        };
        assert_eq!(
            error.to_string(),
            "channelmixerrgb: darktable's parameters version 2 hold the colourfulness of \
             versions 1 and 2, which is not ported"
        );
    }
}
