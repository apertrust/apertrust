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

use crate::definition::ControlError;
use crate::testing::definition::coordinate;
use crate::values::ControlValue;

#[test]
fn a_coordinate_takes_numbers_in_its_range() {
    let total = coordinate("total");
    assert_eq!(total.check(&ControlValue::Number(2.0)), Ok(2.0));
    assert!(matches!(
        total.check(&ControlValue::Number(2.01)),
        Err(ControlError::OutOfRange {
            control: "total",
            ..
        })
    ));
    assert!(total.check(&ControlValue::Number(f32::NAN)).is_err());
    assert!(matches!(
        total.check(&ControlValue::Bool(true)),
        Err(ControlError::WrongKind {
            control: "total",
            ..
        })
    ));
}
