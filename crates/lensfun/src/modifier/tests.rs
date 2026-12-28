// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

use super::Modify;

#[test]
fn flags_combine_and_intersect_as_lensfun_s_int() {
    let flags = Modify::TCA | Modify::DISTORTION;
    assert_eq!(flags.bits(), 0x09);
    assert!(flags.intersects(Modify::DISTORTION));
    assert!(!flags.intersects(Modify::VIGNETTING | Modify::GEOMETRY | Modify::SCALE));
    assert!(Modify::ALL.intersects(Modify::SCALE));
    assert!(!Modify::NONE.intersects(Modify::ALL));
    let mut more = Modify::from_bits(0x02);
    more |= Modify::SCALE;
    assert_eq!(more, Modify::VIGNETTING | Modify::SCALE);
}
