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

//! Golden cases: one darktable module each.
//!
//! Every case renders a raw through darktable twice, with the module under test off and
//! on. The first render is the module's input, the second its expected output. Modules
//! that run after it in darktable's pipeline and change the image (tone mappers) are
//! switched off in both renders, so the two differ only by the module.
//!
//! The sidecars in `cases/` come from darktable's integration tests (the
//! darktable-tests repository, commit 3f2d1ab of 2026-10-22), unchanged unless a case's
//! comment says what was edited.
//!
//! An operation of Apertrust's own has no darktable module to render (decision 131): its
//! cases, in [`OWN`], name only its values, and only `gradient --synthetic` runs them,
//! on the synthetic sweep.

use anyhow::{Result, bail};

use crate::darktable::Reference;
use crate::delta_e::Tolerance;

#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub name: &'static str,
    /// The module under test, as darktable names its operation.
    pub operation: &'static str,
    /// The raw: a file name in the darktable integration-test images, or, to compare a
    /// camera they lack, its path in the raw.pixls.us corpus, `Make/Model/file`.
    pub image: &'static str,
    /// The darktable sidecar with the module's history entry.
    pub xmp: &'static str,
    /// Later operations switched off in both renders.
    pub disable: &'static [&'static str],
    /// An unmasked operation whose blend settings replace the module's, when the source
    /// test applies the module through a mask. Masks belong to the layer system; module
    /// cases test the whole image.
    pub unmask_like: Option<&'static str>,
    /// darktable settings, `key=value`, given to both renders with `--conf`, as a test's
    /// `CONFIG` sets them: the warp interpolator, which the case's plan reads as its image
    /// context's.
    pub conf: &'static [&'static str],
    pub tolerance: Tolerance,
    /// The darktable-cli its references render with: the reference release's; for an
    /// operation ported from a commit of darktable's master, that commit's nightly build
    /// (decision 27); for Lens correction and Rotate and perspective, the next release's
    /// package (decisions 3 and 166).
    /// Each is checked against its version, which is hashed into the case's cache key.
    pub reference: Reference,
}

pub const CASES: &[Case] = &[
    Case {
        // Test 0001-exposure: +1 EV, zero black level. darktable runs exposure before the
        // input colour matrix; a pure gain commutes with it, so the Rec2020 renders still
        // differ by exactly this module.
        name: "exposure",
        operation: "exposure",
        image: "mire1.cr2",
        xmp: include_str!("../cases/exposure.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0152-rgb-primaries: every setting off its default, the tint hue 33.2° at
        // purity 13.4%, red +9.5° at 84.3%, green -8.2° at 123.5%, blue +13.1° at 82%.
        // Sigmoid runs after it and changes the image.
        name: "primaries",
        operation: "primaries",
        image: "mire1.cr2",
        xmp: include_str!("../cases/primaries.xmp"),
        disable: &["sigmoid"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0083-colorbalancergb.
        name: "colorbalancergb",
        operation: "colorbalancergb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/colorbalancergb.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0093-colorbalancergb-ucs: params version 5 with the darktable UCS
        // saturation formula, chroma, saturation and brilliance per range, vibrance.
        name: "colorbalancergb-ucs",
        operation: "colorbalancergb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/colorbalancergb-ucs.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0159-coloreq-guided-filter: params version 1, which darktable
        // migrates to version 4, with the guided filter, darktable's default: a hue
        // analysis radius of 2, whose prefilter runs on the image itself, and an effect
        // radius of 25, whose guide runs on a grid a fourth of it. Sigmoid runs after it
        // and changes the image.
        name: "colorequal",
        operation: "colorequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/colorequal.xmp"),
        disable: &["sigmoid"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0158-coloreq-no-guided-filter: params version 1 without the guided
        // filter, so per pixel. The sidecar has two entries for the module; the second
        // is active.
        name: "colorequal-no-filter",
        operation: "colorequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/colorequal-no-filter.xmp"),
        disable: &["sigmoid"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0089-blurs, which blurs through drawn masks; here it covers the whole image.
        // A spatial module, so it needs the full-resolution renders.
        name: "blurs",
        operation: "blurs",
        image: "mire1.cr2",
        xmp: include_str!("../cases/blurs.xmp"),
        disable: &["filmicrgb"],
        unmask_like: Some("channelmixerrgb"),
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0175-agx: every look control, hue restoration, Adobe RGB base primaries
        // with custom insets, rotations, outsets and unrotations, linear sections, target
        // black and white, gamma 2.3. The sidecar has two AgX entries; the second is
        // active. No later tone mapper to disable.
        name: "agx",
        operation: "agx",
        image: "mire1.cr2",
        xmp: include_str!("../cases/agx.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0174-agx-default: params version 4, which darktable migrates to its
        // scene-referred defaults.
        name: "agx-default",
        operation: "agx",
        image: "mire1.cr2",
        xmp: include_str!("../cases/agx-default.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0186-agx-sdr-legacy: the version 7 defaults on a raw with clipped
        // highlights. Tests 0187 to 0189 render identically in darktable (HLG
        // output, which the harness replaces with linear Rec2020, and params version 8,
        // which the reference release replaces with its defaults), so they are not cases.
        name: "agx-highlights",
        operation: "agx",
        image: "hlrecovery.arw",
        xmp: include_str!("../cases/agx-highlights.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0174-agx-default, edited: its AgX entry is replaced by version 7 params,
        // the scene-referred defaults of test 0186 with look lift 0.05, slope 0.95,
        // brightness 1.2, saturation 0.85, hue restoration 0, range -2 to +2.5 EV with
        // the pivot at mid-grey (which needs the toe's and the shoulder's fallback
        // curves), sRGB base primaries and "reverse all". It covers the paths no
        // integration test reaches.
        name: "agx-edges",
        operation: "agx",
        image: "mire1.cr2",
        xmp: include_str!("../cases/agx-edges.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0174-agx-default, edited: its AgX entry is replaced by version 7 params,
        // the scene-referred defaults of test 0186 with auto gamma on and the pivot off
        // mid-grey (x 0.55, output 0.2, so gamma 2.69 from `log2(0.2) / log2(0.55)`).
        // It covers the one curve path no other case reaches.
        name: "agx-auto-gamma",
        operation: "agx",
        image: "mire1.cr2",
        xmp: include_str!("../cases/agx-auto-gamma.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    // Sigmoid (docs/ports/sigmoid.md, Test plan). No later tone mapper is on in these
    // sidecars, so none is disabled.
    Case {
        // Test 0097-sigmoid: params version 1, per channel, contrast 1.788, skew 0.36,
        // hue preservation 50.62%, the working profile's primaries unmodified.
        name: "sigmoid",
        operation: "sigmoid",
        image: "mire1.cr2",
        xmp: include_str!("../cases/sigmoid.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0151-sigmoid-no-hue-preservation: test 0097's settings with hue
        // preservation 0. The sidecar has two sigmoid entries; the second is active.
        name: "sigmoid-no-hue-preservation",
        operation: "sigmoid",
        image: "mire1.cr2",
        xmp: include_str!("../cases/sigmoid-no-hue-preservation.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0182-sigmoid-sdr-legacy: params version 3 at darktable's defaults, on a raw
        // with clipped highlights. Tests 0183 to 0185 render identically in the reference
        // release (PQ output, which the harness replaces with linear Rec2020, and params
        // version 4, which it replaces with its defaults), so they are not cases.
        name: "sigmoid-default",
        operation: "sigmoid",
        image: "hlrecovery.arw",
        xmp: include_str!("../cases/sigmoid-default.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0097, edited: its sigmoid entry is params version 3, RGB ratio, contrast
        // 1.35, skew -0.3, target white 95%, target black 0.8%, with primaries set (insets
        // 0.1, 0.1 and 0.15, rotations 2°, -1° and -3°, purity 0.3, sRGB base), which RGB
        // ratio ignores. No integration test covers RGB ratio.
        name: "sigmoid-rgb-ratio",
        operation: "sigmoid",
        image: "mire1.cr2",
        xmp: include_str!("../cases/sigmoid-rgb-ratio.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0097, edited: its sigmoid entry is params version 3, per channel, contrast
        // 1.6, skew -0.15, target black 0.05%, hue preservation 70%, sRGB base primaries
        // with insets 0.12, 0.08 and 0.2, rotations 2°, -1.5° and -3.5°, purity 0.4. No
        // integration test covers the primaries section.
        name: "sigmoid-primaries",
        operation: "sigmoid",
        image: "mire1.cr2",
        xmp: include_str!("../cases/sigmoid-primaries.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0060-rgbcurve-indep: independent channels, a monotone Hermite curve each
        // (9, 5 and 5 nodes), middle grey compensated. No later module to disable.
        name: "rgbcurve",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    // The other modes, each test 0060's sidecar with the rgbcurve entry's curve types,
    // mode, middle grey compensation and preserve colours edited and its nodes kept;
    // the linked modes use the red curve's nine nodes.
    Case {
        // Independent channels, uncompensated: a cubic spline for red, Catmull-Rom for
        // green, monotone Hermite for blue.
        name: "rgbcurve-independent",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-independent.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by luminance, cubic spline, compensated.
        name: "rgbcurve-luminance",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-luminance.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, no colour preservation (the curve on each channel), Catmull-Rom,
        // uncompensated.
        name: "rgbcurve-none",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-none.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by max RGB, monotone Hermite, compensated.
        name: "rgbcurve-max",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-max.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by average RGB, cubic spline, uncompensated.
        name: "rgbcurve-average",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-average.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by sum RGB, Catmull-Rom, compensated.
        name: "rgbcurve-sum",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-sum.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by norm RGB, monotone Hermite, uncompensated.
        name: "rgbcurve-norm",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-norm.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by basic power, cubic spline, compensated.
        name: "rgbcurve-power",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-power.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Two instances (decision 140): rgbcurve-luminance's curve as the first, then test
        // 0060's independent curves as a second instance, `multi_priority` 1, which the
        // sidecar's `iop_order_list`, darktable's v3.0 order, runs right after it.
        name: "rgbcurve-instances",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgbcurve-instances.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Curves' Luma tab as darktable sets it up (docs/tools/curves.md): linked,
        // preserving colours by luminance, middle grey compensated, its ends moved to
        // (0, 0.04) and (1, 0.96).
        name: "curves-luma",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/curves-luma.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Curves' RGB tab: linked, preserving none, a centripetal spline, its black end
        // lifted to (0, 0.02) and its white end lowered to (1, 0.95).
        name: "curves-rgb",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/curves-rgb.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Curves' Red, Green and Blue tabs: independent, green's ends at (0, 0.03) and
        // (0.97, 1), blue's white end at (1, 0.9) through a cubic spline.
        name: "curves-channels",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/curves-channels.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Every tab at once (T22): the three cases' instances, Luma's, RGB's, then Red,
        // Green and Blue's, `multi_priority` 0 to 2, in darktable's order.
        name: "curves-tabs",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/curves-tabs.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Curves' Works on Final tones (decision 151): `curves-luma`'s Luma curve, its ends
        // at the corners, right after AgX at darktable's defaults, where the sidecar's
        // `iop_order_list`, darktable's v3.0 order with rgb curve moved after agx, runs it.
        // The input render holds AgX's black a hair below 0, where darktable's pipe has it
        // a hair above, so a lifted black end would leave it black here and lift it there.
        name: "curves-final-tones",
        operation: "rgbcurve",
        image: "mire1.cr2",
        xmp: include_str!("../cases/curves-final-tones.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0054-rgblevels-linked: linked, preserve colours by luminance, levels
        // 0.0116, 0.355 and 0.621 (power 1.34). No later module to disable.
        name: "rgblevels",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0055-rgblevels-indep: test 0054's levels on independent channels (powers
        // 1.34, 1.31 and 1.77). The sidecar has two rgblevels entries; the second is
        // active.
        name: "rgblevels-independent",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels-independent.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Levels' tabs at once (decision 150): Luma's instance, test 0054's linked levels
        // preserving colours by luminance, then Red, Green and Blue's, independent, levels
        // (0, 0.48, 0.95), (0.01, 0.5, 1) and (0.02, 0.55, 0.9), `multi_priority` 0 and 1,
        // in darktable's order.
        name: "levels-tabs",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/levels-tabs.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Levels' Works on Final tones (decision 151): test 0054's linked levels, Luma's
        // instance, right after AgX at darktable's defaults, where the sidecar's
        // `iop_order_list`, darktable's v3.0 order with rgb levels moved after agx, runs it.
        name: "levels-final-tones",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/levels-final-tones.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    // The other ways of preserving colours, each test 0054's sidecar with the rgblevels
    // entry's preserve colours and red (linked) levels edited, green's and blue's kept:
    // powers below 1 and above, black at 0 and white at 1 among them. No black point is
    // a value the synthetic sweep holds, where the kink at black would fail
    // `gradient --synthetic` (docs/ports/rgblevels.md, Test plan).
    Case {
        // Linked, no colour preservation (the levels on each channel), levels 0.0165,
        // 0.35 and 0.8 (power 0.71).
        name: "rgblevels-none",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels-none.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by max RGB, levels 0.02, 0.45 and 0.95 (power 0.84).
        name: "rgblevels-max",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels-max.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by average RGB, levels 0, 0.35 and 0.9 (power 0.60).
        name: "rgblevels-average",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels-average.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by sum RGB, levels 0.05, 0.6 and 1 (power 1.44); a
        // sum often passes white.
        name: "rgblevels-sum",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels-sum.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by norm RGB, levels 0.008, 0.25 and 0.7 (power 0.50).
        name: "rgblevels-norm",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels-norm.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Linked, preserve colours by basic power, levels 0.03, 0.55 and 0.85 (power
        // 1.85).
        name: "rgblevels-power",
        operation: "rgblevels",
        image: "mire1.cr2",
        xmp: include_str!("../cases/rgblevels-power.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0045-vignetting with 16-bit dithering, its only edit: a fixed ratio of
        // 1.172, shape 1.49, the centre at (-0.116, 0.13), brightness -0.968, saturation
        // -0.82, unbound. With dithering on, darktable's CPU path takes the raised-cosine
        // fall-off the kernel always takes. darktable's 8-bit noise, drawn in an order
        // that depends on its thread count, alone fails the max tolerance; the 16-bit
        // noise is 256 times weaker, and the operation, which does not port the noise,
        // renders every vignette case without it (docs/ports/vignette.md, Dithering). No
        // later module to disable.
        name: "vignette",
        operation: "vignette",
        image: "mire1.cr2",
        xmp: include_str!("../cases/vignette.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    // The other modes, each test 0045's sidecar with the vignette entry's params edited,
    // dithering at 16 bits. No band edge or centre falls exactly on a pixel of the test image
    // or the synthetic sweep, no ratio is 1 and no brightness 0, the kinks a finite
    // difference would straddle (docs/ports/vignette.md, Test plan).
    Case {
        // The automatic ratio, shape 0.83, fall-off from 41.3% over 77.7%, brightness
        // -0.613, saturation -0.271, the centre at (0.237, -0.168).
        name: "vignette-autoratio",
        operation: "vignette",
        image: "mire1.cr2",
        xmp: include_str!("../cases/vignette-autoratio.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // A fixed ratio of 0.63 (narrower than tall), shape 0.37 (a rounded rectangle),
        // fall-off from 23.7% over 112.3%, brightness -0.57, saturation +0.29, the centre
        // at (0.071, 0.311).
        name: "vignette-narrow",
        operation: "vignette",
        image: "mire1.cr2",
        xmp: include_str!("../cases/vignette-narrow.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Shape 3.7 (a four-pointed star), a fixed ratio of 1.61, fall-off from 31.7% over
        // 83.6%, brightness -0.81, saturation -0.37, the centre at (-0.29, -0.077).
        name: "vignette-star",
        operation: "vignette",
        image: "mire1.cr2",
        xmp: include_str!("../cases/vignette-star.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Clipped (unbound off), a white vignette: brightness +0.413, saturation +0.372, a
        // fixed ratio of 0.87, shape 1.13, fall-off from 52.9% over 46.3%, the centre at
        // (-0.043, 0.197).
        name: "vignette-clip",
        operation: "vignette",
        image: "mire1.cr2",
        xmp: include_str!("../cases/vignette-clip.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // A white vignette, unclipped: brightness +0.37 (added to every channel),
        // saturation -0.43, a fixed ratio of 1.37, shape 1.71, fall-off from 47.3% over
        // 61.9%, the centre at (0.153, 0.087).
        name: "vignette-white",
        operation: "vignette",
        image: "mire1.cr2",
        xmp: include_str!("../cases/vignette-white.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    // Local contrast (docs/ports/bilat.md, Test plan).
    Case {
        // Test 0002-local-contrast: the local laplacian filter, darktable's default mode,
        // at its defaults (detail 125%, highlights and shadows 50%, mid-tone range 0.5),
        // after exposure +1 EV. No later module to disable; no mask.
        name: "bilat",
        operation: "bilat",
        image: "mire1.cr2",
        xmp: include_str!("../cases/bilat.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0002, edited: the bilat entry's mode is the bilateral grid, with the
        // coarseness (50) and contrast (20) darktable's sliders show when the mode is
        // chosen, and detail 200% (1.0, darktable showing it 100% more), so the module's
        // effect is well above the tolerance; no darktable test covers the mode.
        name: "bilat-bilateral",
        operation: "bilat",
        image: "mire1.cr2",
        xmp: include_str!("../cases/bilat-bilateral.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    // Filmic rgb (docs/ports/filmicrgb.md, Test plan): darktable's own tests, unchanged,
    // each run as a one-instance plan. No later module changes the image in them.
    Case {
        // Test 0014-filmic-rgb: params version 1, migrated to colour science v3 (2019)
        // and spline v3, the power norm, custom grey 9.225 %, reconstruction on but 6 EV
        // over the white, past every pixel.
        name: "filmicrgb",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0037-filmic-reconstruction: params version 4 (spline 2020, converted), v4
        // (2020), the power norm, soft toe and hard shoulder, highlight reconstruction at
        // +0.5 EV with one iteration and no noise, darktable's raw-stage highlight
        // reconstruction off.
        name: "filmicrgb-reconstruction",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb-reconstruction.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0092-filmicrgb-v6: params version 5, v6 (2022) without chrominance
        // preservation, safe curves, reconstruction at +3 EV with one iteration and
        // gaussian noise; its custom module order runs colour correction before it.
        name: "filmicrgb-v6",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb-v6.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0138-filmic-v7: v7 (2023), safe curves, balance 5.08 %, reconstruction at
        // +3 EV with one iteration and poissonian noise.
        name: "filmicrgb-v7",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb-v7.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0139-filmicrgb-v3-nochroma, its second entry: v3 (2019) without
        // chrominance preservation, a safe toe and soft shoulder, custom grey.
        name: "filmicrgb-v3-nochroma",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb-v3-nochroma.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0140-filmicrgb-v4-nochroma, its second entry: v4 (2020) without
        // chrominance preservation, a safe toe and hard shoulder, balance -10 %.
        name: "filmicrgb-v4-nochroma",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb-v4-nochroma.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0141-filmicrgb-v5-nochroma, its third entry: v5 (2021) without chrominance
        // preservation, safe curves, reconstruction off.
        name: "filmicrgb-v5-nochroma",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb-v5-nochroma.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0142-filmicrgb-v6-euclidean: v6 (2022) on the euclidean norm, safe curves,
        // reconstruction at +3 EV with one iteration.
        name: "filmicrgb-v6-euclidean",
        operation: "filmicrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/filmicrgb-v6-euclidean.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0050-bloom (docs/ports/bloom.md, Test plan): size 40%, threshold 85%,
        // strength 70%, so a box radius of 104 at full resolution. No later module to
        // disable; no mask.
        name: "bloom",
        operation: "bloom",
        image: "mire1.cr2",
        xmp: include_str!("../cases/bloom.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0051-soften (docs/ports/soften.md, Test plan): size 33%, saturation 100%,
        // brightness 0.5 EV, mix 75%, so a box radius of 15 at full resolution, from
        // mire1's readout. No later module to disable; no mask.
        name: "soften",
        operation: "soften",
        image: "mire1.cr2",
        xmp: include_str!("../cases/soften.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0059-grain: lightness, the coarsest grain (6400 ISO), strength 100%,
        // mid-tones bias 100%. No later module to disable; no mask.
        name: "grain",
        operation: "grain",
        image: "mire1.cr2",
        xmp: include_str!("../cases/grain.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0059, edited: the grain entry's params are 100 ISO, near darktable's finest
        // grain, where the noise's positions reach furthest, strength 37.3%, mid-tones
        // bias 52.7%.
        name: "grain-fine",
        operation: "grain",
        image: "mire1.cr2",
        xmp: include_str!("../cases/grain-fine.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0059, edited: the hue channel, which darktable's process() ignores like
        // every channel, 2300 ISO, strength 52%, mid-tones bias 11.5%.
        name: "grain-channel",
        operation: "grain",
        image: "mire1.cr2",
        xmp: include_str!("../cases/grain-channel.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0059, edited: params version 1 (channel, scale, strength), which darktable
        // migrates with a mid-tones bias of 0: the RGB channel, 1150 ISO, strength 64.5%.
        name: "grain-v1",
        operation: "grain",
        image: "mire1.cr2",
        xmp: include_str!("../cases/grain-v1.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0186-agx-sdr-legacy's sidecar with a grain entry added after AgX, as
        // Apertrust runs grain on the tone mapper's output: another image, so another
        // offset and shape, 3200 ISO, strength 71.3%, mid-tones bias 83%.
        name: "grain-agx",
        operation: "grain",
        image: "hlrecovery.arw",
        xmp: include_str!("../cases/grain-agx.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    // Color calibration (docs/ports/channelmixerrgb.md, Test plan), ported from darktable's
    // master, which renders every case (decision 27). A sidecar's channelmixerrgb entries
    // are one instance; the last before the history's end is the one darktable renders.
    Case {
        // Test 0085-channelmixerrgb: CAT16, a custom illuminant (0.30981, 0.32762),
        // normalised mixer rows (-0.969, 0.476, 0), (0, -0.479, 0) and (0, 0, 1),
        // colourfulness (0.215, -0.953, -0.544), brightness (0.184, -0.305, 0.138),
        // gamut compression 1, clipping.
        name: "channelmixerrgb",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0126-CAT-linear-Bradford: test 0085's settings with linear Bradford. No
        // later module to disable.
        name: "channelmixerrgb-linear-bradford",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-linear-bradford.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0127-CAT-nonlinear-Bradford: the same with non-linear Bradford.
        name: "channelmixerrgb-bradford",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-bradford.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0128-CAT-adapt-XYZ: the same in XYZ.
        name: "channelmixerrgb-xyz",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-xyz.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0174-agx-default: darktable's scene-referred default chain, "as shot to
        // reference" with colorin's late correction in the input, CAT16, daylight at
        // 3927.06 K, which renders the Planckian model, below 4000 K.
        name: "channelmixerrgb-default",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-default.xmp"),
        disable: &["agx"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0146-lens-metadata-xtransIV-modversion-7: the daylight model at 4422 K, on
        // an X-Trans raw.
        name: "channelmixerrgb-daylight",
        operation: "channelmixerrgb",
        image: "xtransIV.raf",
        xmp: include_str!("../cases/channelmixerrgb-daylight.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0095-highlight-opposed: the Planckian model at 4555 K on bright clipped
        // highlights, where the luminance-weighted gamut compression is strongest.
        name: "channelmixerrgb-highlights",
        operation: "channelmixerrgb",
        image: "hlrecovery.arw",
        xmp: include_str!("../cases/channelmixerrgb-highlights.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0085, edited: the active channelmixerrgb entry is darktable's "monochrome
        // | ILFORD HP5+" preset, grey weights (0.253, 0.260, 0.487) normalised, the
        // pipeline's illuminant, XYZ, no gamut compression, clipping: Black and white's
        // path.
        name: "channelmixerrgb-grey",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-grey.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0085, edited: the active entry with adaptation none, so the mixer,
        // colourfulness and brightness work in working RGB.
        name: "channelmixerrgb-bypass",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-bypass.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0085, edited: the active entry with clipping off and gamut compression 4.
        name: "channelmixerrgb-unclipped",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-unclipped.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Test 0165-demosaic-markesteijn-vng, edited: the illuminant is the camera's,
        // with E's (1/3, 1/3) as the stored x and y, darktable's fallback, so that a
        // fallback on either side shows. "As shot to reference", on the X-T4, whose
        // matrix and as-shot multipliers rawler reads as darktable does.
        name: "channelmixerrgb-camera",
        operation: "channelmixerrgb",
        image: "mire1-xtrans.raf",
        xmp: include_str!("../cases/channelmixerrgb-camera.xmp"),
        disable: &["sigmoid"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    // From White balance, darktable's master's default illuminant (decision 27): test
    // 0174's chain with the channelmixerrgb entry at version 4 and From White balance, its
    // stored light left as darktable's defaults wrote it.
    Case {
        // White balance's defaults: temperature at version 4's "as shot to reference",
        // which master migrates to As shot with the late correction.
        name: "channelmixerrgb-from-wb",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-from-wb.xmp"),
        disable: &["agx"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // After a White balance change: temperature version 5, user modified at red 2.3,
        // green 1, blue 1.25, with the late correction.
        name: "channelmixerrgb-from-wb-moved",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-from-wb-moved.xmp"),
        disable: &["agx"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    Case {
        // Without the late correction: temperature version 5, As shot, its coefficients
        // left in the data, so the light comes from the as-shot ones rescaled.
        name: "channelmixerrgb-from-wb-unprepared",
        operation: "channelmixerrgb",
        image: "mire1.cr2",
        xmp: include_str!("../cases/channelmixerrgb-from-wb-unprepared.xmp"),
        disable: &["agx"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Master,
    },
    // The tone equalizer, first its per-pixel path, "preserve details: no". darktable's
    // tests run it in camera RGB, before colorin, where Apertrust runs it too (decision
    // 22), and keep their own module order. The harness hands the operation darktable's
    // linear Rec2020 render, so each sidecar's colorin is edited to the linear Rec2020
    // input profile, an identity, as raw_stage.rs's is: both renders, and the
    // operation's input, are then camera RGB. The tolerance is the port's own, stricter
    // than darktable's (TONEEQUAL).
    Case {
        // Test 0131-toneeq-RGB-max: HSV value, mask exposure +0.13 EV, smoothing √2.
        // Three toneequal entries of one instance; the third renders.
        name: "toneequal-max",
        operation: "toneequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/toneequal-max.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: TONEEQUAL,
        reference: Reference::Release,
    },
    Case {
        // Test 0134-toneeq-geomean: RGB geometric mean, mask exposure +0.15 EV,
        // smoothing √2, test 0131's bands.
        name: "toneequal-geomean",
        operation: "toneequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/toneequal-geomean.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: TONEEQUAL,
        reference: Reference::Release,
    },
    Case {
        // Test 0131, edited: the rendering (third) toneequal entry's smoothing is 1.2
        // rather than √2, where darktable's f32 band solve and an f64 one agree within
        // 3e-5 EV, so the case checks the smoothing, not darktable's rounding.
        name: "toneequal-smoothing",
        operation: "toneequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/toneequal-smoothing.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: TONEEQUAL,
        reference: Reference::Release,
    },
    // The mask filters, EIGF and averaged EIGF, with the same colorin edit. The harness
    // runs the operation as a one-instance engine plan: its mask's whole-image passes,
    // then main (decision 15).
    Case {
        // Test 0080-toneequal-eigf: EIGF on the euclidean norm, darktable's default
        // filter and estimator, blending 5% (radius 98), feathering 1, contrast +0.79 EV,
        // mask exposure -0.51 EV. Two toneequal entries of one instance; the second
        // renders.
        name: "toneequal-eigf",
        operation: "toneequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/toneequal-eigf.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: TONEEQUAL,
        reference: Reference::Release,
    },
    Case {
        // Test 0129-toneeq-RGB-average: averaged EIGF on the RGB average, blending 3%
        // (radius 58), feathering 3, mask exposure +0.13 EV.
        name: "toneequal-average",
        operation: "toneequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/toneequal-average.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: TONEEQUAL,
        reference: Reference::Release,
    },
    Case {
        // Test 0133-toneeq-power: EIGF on the power norm, blending 8% (radius 157),
        // feathering 3, contrast +0.27 EV, mask exposure +0.15 EV, test 0131's bands.
        name: "toneequal-power",
        operation: "toneequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/toneequal-power.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: TONEEQUAL,
        reference: Reference::Release,
    },
    Case {
        // Test 0080, edited: the rendering (second) toneequal entry takes darktable's
        // "compress shadows/highlights | EIGF | strong" mask settings, blending 2%
        // (radius 38), feathering 20, five iterations, contrast 0 and mask exposure
        // -1.57 EV: EIGF's iterated mask at full resolution. Without quantisation, as the
        // preset: a quantised guide makes darktable's own result depend on its binary's
        // last bits wherever the mask sits on a quantisation step, which iterating
        // spreads (docs/ports/toneequal.md, Results).
        name: "toneequal-eigf-iterations",
        operation: "toneequal",
        image: "mire1.cr2",
        xmp: include_str!("../cases/toneequal-eigf-iterations.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: TONEEQUAL,
        reference: Reference::Release,
    },
    // Haze removal runs in camera RGB, after demosaic, in darktable's orders and in
    // Apertrust's, and does not commute with colorin's matrix, so each sidecar's colorin
    // is edited to the linear Rec2020 input profile, an identity, as the tone
    // equalizer's are: both renders, and the kernel's input, are then camera RGB.
    Case {
        // Test 0026-haze-removal: params version 1, strength and distance 0.2, which
        // darktable migrates to its compatibility mode and fixed windows. basecurve, a
        // display-referred curve after colorin, is off in both renders.
        name: "hazeremoval",
        operation: "hazeremoval",
        image: "mire1.cr2",
        xmp: include_str!("../cases/hazeremoval.xmp"),
        disable: &["basecurve"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0166-haze-removal-v2: params version 2, strength 0.9, distance 0.8,
        // compatibility mode off. Its exposure (+0.7 EV) runs after haze removal and
        // does not commute with it, so it is off in both renders; and temperature's
        // preset, "as shot to reference" (4), is edited to "user modified" (2), the
        // same coefficients without colorin's late correction, a per-channel gain after
        // haze removal that does not commute with it either.
        name: "hazeremoval-v2",
        operation: "hazeremoval",
        image: "mire1.cr2",
        xmp: include_str!("../cases/hazeremoval-v2.xmp"),
        disable: &["exposure"],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    },
    Case {
        // Test 0005-orientation-minus-90: rotate 90° anticlockwise, darktable's
        // `ORIENTATION_ROTATE_CCW_90_DEG` (6), after an auto entry. Nothing after
        // orientation but colorin, colorout and gamma, per pixel.
        name: "flip-ccw",
        operation: "flip",
        image: "mire1.cr2",
        xmp: include_str!("../cases/flip-ccw.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: FLIP,
        reference: Reference::Release,
    },
    Case {
        // Test 0006-orientation-plus-90: rotate 90° clockwise, darktable's
        // `ORIENTATION_ROTATE_CW_90_DEG` (5), after an auto entry.
        name: "flip-cw",
        operation: "flip",
        image: "mire1.cr2",
        xmp: include_str!("../cases/flip-cw.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: FLIP,
        reference: Reference::Release,
    },
    Case {
        // Test 0007-orientation-180: rotate 180° (3), the last of three entries, after
        // auto and a quarter turn.
        name: "flip-180",
        operation: "flip",
        image: "mire1.cr2",
        xmp: include_str!("../cases/flip-180.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: FLIP,
        reference: Reference::Release,
    },
    Case {
        // Test 0005-orientation-minus-90, edited: its quarter turn replaced by flip
        // horizontally (2), darktable's preset. darktable's tests mirror only through crop.
        name: "flip-horizontal",
        operation: "flip",
        image: "mire1.cr2",
        xmp: include_str!("../cases/flip-horizontal.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: FLIP,
        reference: Reference::Release,
    },
    Case {
        // Test 0005-orientation-minus-90, edited: its quarter turn replaced by flip
        // vertically (1), darktable's preset.
        name: "flip-vertical",
        operation: "flip",
        image: "mire1.cr2",
        xmp: include_str!("../cases/flip-vertical.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: FLIP,
        reference: Reference::Release,
    },
    Case {
        // Test 0005-orientation-minus-90, edited: its quarter turn replaced by transpose
        // (4), the axes swapped, which EXIF's orientation 5 gives.
        name: "flip-transpose",
        operation: "flip",
        image: "mire1.cr2",
        xmp: include_str!("../cases/flip-transpose.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: FLIP,
        reference: Reference::Release,
    },
    Case {
        // Test 0005-orientation-minus-90, edited: its quarter turn replaced by
        // transverse (7), both flips and the swap, which EXIF's orientation 7 gives.
        name: "flip-transverse",
        operation: "flip",
        image: "mire1.cr2",
        xmp: include_str!("../cases/flip-transverse.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: FLIP,
        reference: Reference::Release,
    },
    // Crop: darktable's integration tests have none for crop alone. Test 0000-nop's
    // history with a crop entry at params version 3 added: a 3:2 window whose export
    // alignment trims both sides, 3518 by 2345 to 3516 by 2344, and a window off centre
    // at freehand, which the alignment leaves (`docs/ports/crop.md`, Test plan).
    Case {
        name: "crop-3-2",
        operation: "crop",
        image: "mire1.cr2",
        xmp: include_str!("../cases/crop-3-2.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: CROP,
        reference: Reference::Release,
    },
    // The whole frame at 3:2, which only the export's alignment trims: 3908 by 2602 to
    // 3906 by 2602, darktable's `modify_roi_out`, read from x 0, `modify_roi_in`'s
    // unaligned corner (`docs/tools/crop.md`, X6).
    Case {
        name: "crop-3-2-whole",
        operation: "crop",
        image: "mire1.cr2",
        xmp: include_str!("../cases/crop-3-2-whole.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: CROP,
        reference: Reference::Release,
    },
    Case {
        name: "crop-freehand",
        operation: "crop",
        image: "mire1.cr2",
        xmp: include_str!("../cases/crop-freehand.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: CROP,
        reference: Reference::Release,
    },
    Case {
        // crop-freehand's frame after Orientation's rotate 90 degrees CW then flip
        // horizontally, pressed in the reference release's GUI, which moved crop's margins
        // (`_crop_handle_flip`) and wrote this sidecar: the window on the turned photo.
        name: "crop-turned",
        operation: "crop",
        image: "mire1.cr2",
        xmp: include_str!("../cases/crop-turned.xmp"),
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: CROP,
        reference: Reference::Release,
    },
    Case {
        // Test 0094-highlight-segmentation: its crop entry darktable's own, params
        // version 1, a 1:1 window from the left edge, which is not exact, so no export
        // aligns it. filmic rgb runs after crop over what crop keeps, its reconstruction
        // reaching past a pixel, so it is off in both renders.
        name: "crop-square-0094",
        operation: "crop",
        image: "hlrecovery.arw",
        xmp: include_str!("../cases/crop-square-0094.xmp"),
        disable: &["filmicrgb"],
        unmask_like: None,
        conf: &[],
        tolerance: CROP,
        reference: Reference::Release,
    },
    // Rotate and perspective: darktable's tests 0018 and 0110 to 0112, the same history
    // with each warp interpolator, version 4 params: rotation 1.14°, lens shifts 0.087
    // and -0.111, shear 0.06, the generic model, margins full. Edited sidecars add what
    // they leave out. Base curve runs after it and does not commute with the warp's
    // interpolation; colorin's and colorout's matrices do, up to their rounding.
    ashift(
        "ashift",
        "mire1.cr2",
        include_str!("../cases/ashift.xmp"),
        &[],
    ),
    ashift(
        "ashift-bilinear",
        "mire1.cr2",
        include_str!("../cases/ashift-bilinear.xmp"),
        &["plugins/lighttable/export/pixel_interpolator_warp=bilinear"],
    ),
    ashift(
        "ashift-lanczos2",
        "mire1.cr2",
        include_str!("../cases/ashift-lanczos2.xmp"),
        &["plugins/lighttable/export/pixel_interpolator_warp=lanczos2"],
    ),
    // darktable lists only bilinear, bicubic and lanczos2, but finds lanczos3 by name.
    ashift(
        "ashift-lanczos3",
        "mire1.cr2",
        include_str!("../cases/ashift-lanczos3.xmp"),
        &["plugins/lighttable/export/pixel_interpolator_warp=lanczos3"],
    ),
    // Test 0018, edited: a largest-area crop's margins, cl 0.05, cr 0.93, ct 0.04 and cb
    // 0.97, so the extent's floor and the clip offset.
    ashift(
        "ashift-crop",
        "mire1.cr2",
        include_str!("../cases/ashift-crop.xmp"),
        &[],
    ),
    // Test 0018, edited: the specific model at 24 mm, crop factor 1.6 and aspect 1.25,
    // lens dependence 100, so the compressions and the aspect's step.
    ashift(
        "ashift-specific",
        "mire1.cr2",
        include_str!("../cases/ashift-specific.xmp"),
        &[],
    ),
    // Test 0018, edited: a rotation of -30° alone, so the box's corners lie outside the
    // photo, where the warp gives 0, and the extent grows.
    ashift(
        "ashift-rotate",
        "mire1.cr2",
        include_str!("../cases/ashift-rotate.xmp"),
        &[],
    ),
    // Test 0018's sidecar on the X-Trans chart.
    ashift(
        "ashift-xtrans",
        "mire1-xtrans.raf",
        include_str!("../cases/ashift-xtrans.xmp"),
        &[],
    ),
    // Test 0018, edited: the same values in darktable 5.6.2's params version 5, with no
    // drawn lines.
    ashift(
        "ashift-v5",
        "mire1.cr2",
        include_str!("../cases/ashift-v5.xmp"),
        &[],
    ),
    // colorin's gamut clipping, one case per clipping profile, and its blue mapping:
    // test 0001-exposure, edited, its colorin entry written as params version 7 with the
    // standard matrix as input and the option under test; its +1 EV exposure, before
    // colorin, puts the chart's light patches above 1, so the clamp's upper bound is
    // reached too. darktable cannot switch colorin off, so each case's input renders it
    // at linear Rec2020 in, with neither option, an identity (`xmp::switch_off`). Its
    // temperature is params version 3, which darktable gives no late correction.
    colorin("colorin-srgb", include_str!("../cases/colorin-srgb.xmp")),
    colorin(
        "colorin-adobe-rgb",
        include_str!("../cases/colorin-adobe-rgb.xmp"),
    ),
    colorin(
        "colorin-rec709",
        include_str!("../cases/colorin-rec709.xmp"),
    ),
    colorin(
        "colorin-rec2020",
        include_str!("../cases/colorin-rec2020.xmp"),
    ),
    // Blue mapping without gamut clipping.
    colorin(
        "colorin-blue-mapping",
        include_str!("../cases/colorin-blue-mapping.xmp"),
    ),
    // Lens correction's embedded-metadata method on Fujifilm's corrections: darktable's
    // tests 0145 and 0146 on `xtransIV.raf`, an X-T3 with a Sigma 18-50mm F2.8 DC DN,
    // rendered by darktable 5.8.0, which the port follows (decision 166). Lens correction
    // runs in camera RGB, before colorin, and its per-channel warps do not commute with
    // colorin's matrix, so each sidecar's colorin is edited to the linear Rec2020 input
    // profile, an identity, as the tone equalizer's are: both renders, and the operation's
    // input, are then camera RGB. Every later operation must commute with it: exposure's
    // black offset (-0.000244) does not commute with the vignetting's gain, and filmic rgb
    // is a tone mapper, so both are off. The X-T3's orientation is normal, so the flip after
    // it moves nothing (docs/ports/lens.md, Test plan).
    lens(
        // Test 0145-lens-metadata-xtransIV-modversion-6: params version 6, embedded
        // metadata, every correction, both fine-tunes 1, not modified. darktable migrates it
        // to version 1 of the embedded algorithm with `has_been_set` false, and so renders
        // the photo's defaults with the method kept: version 2, every correction, every
        // fine-tune 1, the image scale 1.
        "lens-fuji",
        "xtransIV.raf",
        include_str!("../cases/lens-fuji.xmp"),
        &["filmicrgb", "exposure"],
    ),
    lens(
        // Test 0146-lens-metadata-xtransIV-modversion-7: params version 7, its scale
        // fine-tune 0.97232, which darktable's migration leaves unset, so it renders as
        // test 0145. Colour calibration mixes the channels after colorin, so it is off too.
        "lens-fuji-v7",
        "xtransIV.raf",
        include_str!("../cases/lens-fuji-v7.xmp"),
        &["filmicrgb", "exposure", "channelmixerrgb"],
    ),
    lens(
        // Test 0145, edited: its lens entry written as params version 10, set, with every
        // correction, the distortion fine-tune 1.5, vignetting 0.5, TCA red 2 (the top of
        // its range), TCA blue 0.5, and the image scale 1.05.
        "lens-fuji-finetune",
        "xtransIV.raf",
        include_str!("../cases/lens-fuji-finetune.xmp"),
        &["filmicrgb", "exposure"],
    ),
    lens(
        // Test 0145, edited: its lens entry written as params version 10, set, with only
        // TCA and every fine-tune 1, where Fujifilm's knots still move with the distortion,
        // which is off.
        "lens-fuji-tca",
        "xtransIV.raf",
        include_str!("../cases/lens-fuji-tca.xmp"),
        &["filmicrgb", "exposure"],
    ),
    lens(
        // Test 0145, edited: its lens entry written as params version 10, set, with every
        // correction, every fine-tune 1 and the image scale 1, and the manual vignette
        // correction, which applies its gain before them: strength 0.5, radius 0.3,
        // steepness 0.7.
        "lens-vignette",
        "xtransIV.raf",
        include_str!("../cases/lens-vignette.xmp"),
        &["filmicrgb", "exposure"],
    ),
    // Lens correction on Sony's corrections, which darktable's test images do not carry
    // (`hlrecovery.arw`'s fail darktable's own check), so on raw.pixls.us corpus raws
    // (decision 25). Their sidecars are test 0145's history without its rawprepare and
    // demosaic entries, the X-T3's crop and levels and its X-Trans method, so darktable
    // takes its defaults for the raw; colorin keeps the linear Rec2020 input profile, and
    // the same operations are off. Both raws' orientation is normal.
    lens(
        // The ILCE-7RM5's lossless large ARW with an FE 50mm F1.2 GM: 16 knots, the
        // corpus's strongest vignetting. Test 0145's lens entry, not set, so darktable's
        // defaults for the photo: every correction, every fine-tune 1, the image scale 1.
        "lens-sony",
        "Sony/ILCE-7RM5/7RM5-LosslessCompressedLarge.ARW",
        include_str!("../cases/lens-sony.xmp"),
        &["filmicrgb", "exposure"],
    ),
    lens(
        // The ILCE-6400 with an E PZ 18-105mm F4 G OSS: 11 knots, pincushion distortion of
        // 13% at the last. `lens-fuji-finetune`'s lens entry, set: distortion 1.5,
        // vignetting 0.5, TCA red 2, TCA blue 0.5, the image scale 1.05. Its ARW is lossy,
        // which the case's input, darktable's render, does not see: only its tags are read.
        "lens-sony-11",
        "Sony/ILCE-6400/DSC00087.ARW",
        include_str!("../cases/lens-sony-11.xmp"),
        &["filmicrgb", "exposure"],
    ),
    // Lens correction on a DNG's OpcodeList3, which darktable's test images do not carry,
    // so on a corpus raw too, with the Sony cases' history.
    lens(
        // The Leica Q2's DNG: a WarpRectilinear of three planes, barrel distortion of 9% at
        // the corner and each plane's own scale, its chromatic aberration; no
        // FixVignetteRadial. Test 0145's lens entry, not set, so darktable's defaults:
        // every correction, every fine-tune 1, the image scale 1. Its orientation is
        // normal.
        "lens-dng",
        "Leica/Q2/L1000750.DNG",
        include_str!("../cases/lens-dng.xmp"),
        &["filmicrgb", "exposure"],
    ),
    // Lens correction on Olympus's maker note, which darktable's test images do not carry,
    // so on a corpus raw too, with the Sony cases' history.
    lens(
        // The OM-1 Mark II's ORF with an M.12-40mm F2.8: the polynomials of barrel
        // distortion, 1.2% at the corner, and of red's and blue's chromatic aberration; no
        // vignetting. Test 0145's lens entry, not set, so darktable's defaults: every
        // correction, every fine-tune 1, the image scale 1. Its orientation is normal.
        "lens-olympus",
        "OM System/OM-1 Mark II/20mp-12bit.orf",
        include_str!("../cases/lens-olympus.xmp"),
        &["filmicrgb", "exposure"],
    ),
    // Lens correction on Panasonic's DistortionInfo, new in darktable 5.8.0, which
    // darktable's test images do not carry, so on corpus raws too, with the Sony cases'
    // history. Both lens entries are test 0145's, not set, so darktable's defaults: every
    // correction, every fine-tune 1, the image scale 1; Panasonic records no vignetting or
    // chromatic aberration. Both raws' orientation is normal.
    lens(
        // The DC-GH6's RW2: barrel distortion, 1.5% at the corner.
        "lens-panasonic",
        "Panasonic/DC-GH6/1-1.RW2",
        include_str!("../cases/lens-panasonic.xmp"),
        &["filmicrgb", "exposure"],
    ),
    lens(
        // The DC-S5M2's mechanical shutter RW2, a full-frame body: pincushion distortion,
        // 0.5% at the corner.
        "lens-panasonic-s5m2",
        "Panasonic/DC-S5M2/P1126458_mechanical.RW2",
        include_str!("../cases/lens-panasonic-s5m2.xmp"),
        &["filmicrgb", "exposure"],
    ),
    // Lens correction's Lensfun method (docs/ports/lens-lensfun.md, Test plan): lensfun's
    // database, the copy in `data/lensfun/`, which darktable-cli must read alone
    // (`DarktableCli::pinning_lensfun`). The sidecars are darktable's tests 0096, 0097
    // and 0151, each with colorin edited to the linear Rec2020 input profile, as the
    // embedded method's are, and colour calibration, filmic rgb, sigmoid and exposure,
    // which do not commute with it, off. Both raws' orientation is normal.
    lensfun(
        // Test 0096-lensfun on `hlrecovery.arw`, whose Sony corrections fail darktable's
        // check: version 5, `modified` 0, so the photo's defaults. The DSC-RX100M3's fixed
        // lens found with no name, the DSC-RX100 III & compatibles at crop 2.73, 8.8 mm
        // f/5.6 at 1000 m: ptlens distortion, poly3 TCA, vignetting interpolated between
        // f/5 and f/8, and the automatic scale.
        "lensfun-rx100",
        "hlrecovery.arw",
        include_str!("../cases/lensfun-rx100.xmp"),
        &["filmicrgb", "exposure", "channelmixerrgb"],
        LENSFUN_RX100,
    ),
    lensfun(
        // Test 0151-sigmoid-no-hue-preservation on `mire1.cr2`, the 40D with its
        // profiled denoise before lens: version 9, `has_been_set` 0, so the photo's
        // defaults. The EF 100mm's name finds the EF 100mm f/2.8L Macro IS USM at crop
        // 1.605 first: ptlens distortion and poly3 TCA, no vignetting, 100 mm f/8, the
        // automatic scale.
        "lensfun-40d",
        "mire1.cr2",
        include_str!("../cases/lensfun-40d.xmp"),
        &["filmicrgb", "exposure", "channelmixerrgb", "sigmoid"],
        LENSFUN,
    ),
    lensfun(
        // Test 0097-sigmoid on `mire1.cr2`, lens alone, its profiled denoise off too:
        // version 6, `modified` 0, so the defaults from the EXIF, rawler's lens name and
        // Canon's focus distance, 3.32 m, as `lensfun-40d`.
        "lensfun-40d-defaults",
        "mire1.cr2",
        include_str!("../cases/lensfun-40d-defaults.xmp"),
        LENSFUN_ALONE,
        LENSFUN,
    ),
    lensfun(
        // Test 0097, edited: its lens entry written as params version 10, set, every
        // correction, the camera "Canon EOS 40D" and the lens "Canon EF 70-300mm
        // f/4.5-5.6 DO IS USM" at 120 mm f/8, focused at 5 m, a calibration at crop 1:
        // poly3 distortion interpolated between 100 and 130 mm, poly3 TCA with its square
        // roots off, vignetting interpolated over focal length, aperture and distance,
        // and its automatic scale.
        "lensfun-poly3",
        "mire1.cr2",
        include_str!("../cases/lensfun-poly3.xmp"),
        LENSFUN_ALONE,
        LENSFUN,
    ),
    lensfun(
        // Test 0097, edited: params version 10, set, every correction, the camera "Canon
        // EOS 40D" and the lens "Canon EF 100mm f/2.8L Macro IS USM" (its calibration at
        // crop 1.605) at 100 mm f/8 and 3.32 m, the TCA override at red 1.0005 and blue
        // 0.9995 in its linear model's place, and its automatic scale.
        "lensfun-tca-override",
        "mire1.cr2",
        include_str!("../cases/lensfun-tca-override.xmp"),
        LENSFUN_ALONE,
        LENSFUN,
    ),
    lensfun(
        // Test 0097, edited: params version 10, set, every correction, the camera "Canon
        // EOS 40D" and the lens "Canon EF 8-15mm f/4L Fisheye USM", equisolid, calibrated
        // at crop 1, at 15 mm f/8 and 3.32 m, to rectilinear: lensfun's maps from
        // rectilinear to equirectangular and from it to equisolid, then ptlens
        // distortion, poly3 TCA and vignetting, at its automatic scale, 0.91229570.
        "lensfun-fisheye",
        "mire1.cr2",
        include_str!("../cases/lensfun-fisheye.xmp"),
        LENSFUN_ALONE,
        LENSFUN_FISHEYE,
    ),
    lensfun(
        // Test 0097, edited: params version 10, set, every correction, the EF 100mm at
        // 100 mm f/8 and 3.32 m to fisheye, so with darktable's NaN checks on: lensfun's
        // map from fisheye to rectilinear before ptlens distortion and poly3 TCA, at its
        // automatic scale, 1.00937963.
        "lensfun-to-fisheye",
        "mire1.cr2",
        include_str!("../cases/lensfun-to-fisheye.xmp"),
        LENSFUN_ALONE,
        LENSFUN_TO_FISHEYE,
    ),
    lensfun(
        // Test 0097, edited: params version 10, set, only distortion, the same lens at
        // scale 0.9, so a band at every edge of the output samples outside the input,
        // its positions clamped to the image's last column and row.
        "lensfun-scale",
        "mire1.cr2",
        include_str!("../cases/lensfun-scale.xmp"),
        LENSFUN_ALONE,
        LENSFUN,
    ),
    lensfun(
        // Test 0097, edited: params version 10, set, every correction, the EF 100mm at
        // 100 mm f/8 and 3.32 m in distort mode, with no TCA override: lensfun's inverses,
        // ptlens distortion's and poly3 TCA's by Newton's method, then the scale, at
        // distort mode's automatic scale, 0.99800295.
        "lensfun-distort",
        "mire1.cr2",
        include_str!("../cases/lensfun-distort.xmp"),
        LENSFUN_ALONE,
        LENSFUN_DISTORT,
    ),
];

/// The operations off in a Lensfun case on test 0097's history, lens alone: its profiled
/// denoise, and colour calibration, filmic rgb, sigmoid and exposure after it.
const LENSFUN_ALONE: &[&str] = &[
    "denoiseprofile",
    "filmicrgb",
    "exposure",
    "channelmixerrgb",
    "sigmoid",
];

/// A Lens correction case on `image`, with the later operations `disable` names off,
/// rendered by darktable's next release (decision 166), at [`LENS`].
const fn lens(
    name: &'static str,
    image: &'static str,
    xmp: &'static str,
    disable: &'static [&'static str],
) -> Case {
    Case {
        name,
        operation: "lens",
        image,
        xmp,
        disable,
        unmask_like: None,
        conf: &[],
        tolerance: LENS,
        reference: Reference::Next,
    }
}

/// A Lens correction case on the Lensfun method on `image`, with the later operations
/// `disable` names off, rendered by darktable's next release with its package's Lensfun
/// database alone (decision 166), at `tolerance`.
const fn lensfun(
    name: &'static str,
    image: &'static str,
    xmp: &'static str,
    disable: &'static [&'static str],
    tolerance: Tolerance,
) -> Case {
    Case {
        tolerance,
        ..lens(name, image, xmp, disable)
    }
}

/// A colorin case on darktable's 40D chart, its option set in `xmp`, at darktable's
/// tolerance.
const fn colorin(name: &'static str, xmp: &'static str) -> Case {
    Case {
        name,
        operation: "colorin",
        image: "mire1.cr2",
        xmp,
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    }
}

/// A rotate and perspective case on `image`, with darktable's settings `conf`, base curve
/// off, rendered by darktable's next release, whose warp interpolator it follows
/// (decision 3; #2268), at [`ASHIFT`].
const fn ashift(
    name: &'static str,
    image: &'static str,
    xmp: &'static str,
    conf: &'static [&'static str],
) -> Case {
    Case {
        name,
        operation: "ashift",
        image,
        xmp,
        disable: &["basecurve"],
        unmask_like: None,
        conf,
        tolerance: ASHIFT,
        reference: Reference::Next,
    }
}

/// Rotate and perspective's tolerance: darktable's, but for up to three pixels over its
/// max (decision 127). A position on the photo's edge falls inside or a hair outside it on
/// the last bit of the homography's arithmetic, which darktable's macOS arm64 and x86-64
/// builds round differently, and so does the GPU's fusing of `fma`: a pixel there is the
/// photo's in one and 0 in the other, the Radeon 780M and the RTX 5060 putting different
/// pixels over against the same Linux build. Apertrust follows the arm64 build's order
/// (docs/ports/ashift.md, Golden results).
pub const ASHIFT: Tolerance = Tolerance {
    over_max: 3,
    ..Tolerance::DARKTABLE
};

/// Lens correction's tolerance: its maths is darktable 5.8.0's in f32, so the warp differs
/// only in the last bits of each channel's position, from the GPU's and darktable's
/// release build's fusing and fast maths, which move a sample by up to 2.2e-5 where the
/// image's edges are sharp. On the cases' input, darktable's input to the module
/// (decision 168), that is a mean ΔE2000 below 1e-4 on the M4 and a max of 0.0145 for
/// Fujifilm's cases, about a third of the max allowed, for GPUs that fuse differently;
/// `lens-sony`'s far corner reaches 0.0452, the same last bits at a larger radius. The
/// mean allowed is a fiftieth of the max (docs/ports/lens.md, Golden results).
pub const LENS: Tolerance = Tolerance {
    mean: 0.001,
    max: 0.05,
    over_max: 0,
};

/// The Lensfun method's tolerance on darktable's 40D chart: its maths is lensfun 0.3.4's in
/// f32, computed for every pixel, where darktable 5.8.0 asks lensfun at every eighth pixel
/// and interpolates the positions between (decision 166). On these cases' lenses that grid
/// misses lensfun's positions by at most 1.2e-3 px; on the grid's nodes, where darktable's
/// positions are lensfun's, the ΔE2000 is the last bits of the GPU's arithmetic, at most
/// 0.032 on the M4, and between them the cases reach a mean of 0.0009 and a max of 0.0607.
/// The max allows about 1.6 times that, for GPUs that fuse differently, and the mean about
/// twice (docs/ports/lens-lensfun.md, Golden results).
pub const LENSFUN: Tolerance = Tolerance {
    mean: 0.002,
    max: 0.1,
    over_max: 0,
};

/// The Lensfun method's tolerance on test 0096's RX100 III: as [`LENSFUN`], but its grid
/// misses lensfun's positions by up to 2.9e-3 px, at the 1-inch sensor's strong barrel
/// distortion and the frame's sharp edges between highlights and shadows, where a shift
/// that small moves a dark pixel's ΔE2000 most. On the grid's nodes the case reaches 0.036;
/// between them a mean of 0.0027 and a max of 0.29, which the max allows about 1.4 times
/// and the mean about twice (docs/ports/lens-lensfun.md, Golden results).
pub const LENSFUN_RX100: Tolerance = Tolerance {
    mean: 0.005,
    max: 0.4,
    over_max: 0,
};

/// The Lensfun method's tolerance on a fisheye made rectilinear (`lensfun-fisheye`): as
/// [`LENSFUN`], but darktable's grid, which its check keeps at step 8, bends with the
/// conversion and misses lensfun's positions between its nodes by up to 4.2e-3 px, a mean
/// of 1.4e-3, seven times the 40D's other lenses'. On the grid's nodes the case's ΔE2000
/// is the other cases', at most 0.025 and a mean of 0.0008; between them a mean of 0.0074
/// and a max of 0.27 on the chart's sharp edges, which the max allows about 1.5 times and
/// the mean about twice (docs/ports/lens-lensfun.md, Golden results).
pub const LENSFUN_FISHEYE: Tolerance = Tolerance {
    mean: 0.015,
    max: 0.4,
    over_max: 0,
};

/// The Lensfun method's tolerance on the EF 100mm made a fisheye (`lensfun-to-fisheye`):
/// as [`LENSFUN`], darktable's grid missing lensfun's positions by at most 9.8e-4 px, but
/// the conversion stretches the chart's sharp edges towards the frame's edges, where the
/// same miss reaches a max of 0.0676 between the grid's nodes, a mean of 0.0009; on the
/// nodes at most 0.029. The max allows about 2.2 times that, and the mean about twice
/// (docs/ports/lens-lensfun.md, Golden results): [`LENSFUN`]'s max of 0.1 would leave it
/// about 1.5 times, less than [`LENSFUN`] keeps for its own cases.
pub const LENSFUN_TO_FISHEYE: Tolerance = Tolerance {
    mean: 0.002,
    max: 0.15,
    over_max: 0,
};

/// The Lensfun method's tolerance in distort mode (`lensfun-distort`): as [`LENSFUN`], but
/// lensfun's own positions jump by up to 0.014 px where its Newton iterations, which stop
/// at a residual of 1e-5, take one step fewer than at the radii beside them, and where
/// TCA's inverse starts within that test and moves nothing: on the 40D's EF 100mm three
/// rings, 62 px, 102 px and 1,313 to 1,319 px from the centre. darktable's grid, refined
/// to step 4 and kept there as noise (`_lens_grid_build`), spreads each jump over its
/// cells, where the port computes lensfun's positions for every pixel. Within 8 px of the
/// rings the case reaches a max of 0.405 on the chart's sharp edges; outside them a mean of
/// 0.0005 and a max of 0.048, as [`LENSFUN`]'s cases. The max allows about 1.5 times that,
/// the mean about twice (docs/ports/lens-lensfun.md, Golden results).
pub const LENSFUN_DISTORT: Tolerance = Tolerance {
    mean: 0.002,
    max: 0.6,
    over_max: 0,
};

/// The tone equalizer's tolerance, for smoothing up to 1.5: its maths is darktable's but
/// for the band fit in f64 and the curve evaluated rather than read from a table, which
/// together move the correction by at most about 1e-3 EV, 0.015 ΔE2000 on any colour.
/// The max allows three times that, the mean a fifth of the max
/// (docs/ports/toneequal.md, Test plan).
pub const TONEEQUAL: Tolerance = Tolerance {
    mean: 0.01,
    max: 0.05,
    over_max: 0,
};

/// Orientation's tolerance: none. It moves whole pixels and computes nothing, and every
/// operation after it in its cases is per pixel, so its output is darktable's bit for bit
/// (docs/ports/flip.md, Test plan).
pub const FLIP: Tolerance = Tolerance {
    mean: 0.0,
    max: 0.0,
    over_max: 0,
};

/// Crop's: a window of darktable's input is its output bit for bit.
pub const CROP: Tolerance = Tolerance {
    mean: 0.0,
    max: 0.0,
    over_max: 0,
};

pub fn find(name: &str) -> Option<&'static Case> {
    CASES.iter().find(|case| case.name == name)
}

/// The gradient check's cases of operations of Apertrust's own, with no image or sidecar:
/// each names its values in its port module (`ports::tones`).
pub const OWN: &[Case] = &[own("tones", "tones"), own("tones-mixed", "tones")];

const fn own(name: &'static str, operation: &'static str) -> Case {
    Case {
        name,
        operation,
        image: "",
        xmp: "",
        disable: &[],
        unmask_like: None,
        conf: &[],
        tolerance: Tolerance::DARKTABLE,
        reference: Reference::Release,
    }
}

impl Case {
    /// A case of an operation of Apertrust's own, among [`OWN`]: no darktable render.
    pub fn is_own(&self) -> bool {
        self.xmp.is_empty()
    }

    /// The case's line in `list`: its operation and image, or for one of Apertrust's own
    /// that only the gradient check on the synthetic sweep runs it.
    pub fn listing(&self) -> String {
        if self.is_own() {
            format!(
                "{:<18} {}, Apertrust's own: gradient --synthetic only",
                self.name, self.operation
            )
        } else {
            format!("{:<18} {} on {}", self.name, self.operation, self.image)
        }
    }
}

/// The gradient check's cases by name, every one when none is named: among [`CASES`],
/// and on the synthetic sweep among [`OWN`] too, which have no image of their own.
pub fn select_gradient(names: &[String], synthetic: bool) -> Result<Vec<&'static Case>> {
    let own = if synthetic { OWN } else { &[] };
    if names.is_empty() {
        return Ok(CASES.iter().chain(own).collect());
    }
    names
        .iter()
        .map(
            |name| match find(name).or_else(|| OWN.iter().find(|case| case.name == *name)) {
                Some(case) if case.is_own() && !synthetic => {
                    bail!("{name} is Apertrust's own, with no image: run it with --synthetic")
                }
                Some(case) => Ok(case),
                None => bail!("no case named {name:?}"),
            },
        )
        .collect()
}
