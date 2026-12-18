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

//! The pipeline order (decision 22): no two operations share a slot, the numbers rise
//! with the stages so the number alone gives the order, and every built-in operation sits
//! where `crates/operations/order.md`'s table puts it, on an unedited photo or not as it says,
//! its second slot too where it has one (decision 151).

use apertrust_operations::{KERNELS, OPERATIONS};

/// One row of `crates/operations/order.md`'s table: the operation's id, one of its slots as a
/// manifest prints it (`working space 28.5`), and whether an unedited photo runs it. An
/// operation with a second slot has a second row, after its first.
struct Row {
    id: String,
    slot: String,
    unedited: bool,
}

/// The rows of `crates/operations/order.md`'s table.
fn table() -> Vec<Row> {
    // A Windows checkout may end its lines with CRLF.
    let doc = include_str!("../order.md").replace("\r\n", "\n");
    doc.lines()
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        // The header and its rule.
        .skip(2)
        .map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let id = cells[1].split_whitespace().next().unwrap_or_default();
            Row {
                id: id.to_owned(),
                slot: cells[2].to_owned(),
                unedited: cells[3] == "yes",
            }
        })
        .collect()
}

#[test]
fn every_operation_sits_where_the_order_table_puts_it() {
    let rows = table();
    assert!(rows.len() >= OPERATIONS.len(), "{} rows", rows.len());
    for operation in OPERATIONS {
        let manifest = operation.manifest();
        let listed: Vec<&Row> = rows.iter().filter(|row| row.id == manifest.id).collect();
        assert!(
            !listed.is_empty(),
            "{} is not in order.md's table",
            manifest.id
        );
        let slots: Vec<&str> = listed.iter().map(|row| row.slot.as_str()).collect();
        let declared: Vec<String> = [Some(manifest.slot), manifest.second_slot]
            .into_iter()
            .flatten()
            .map(|slot| slot.to_string())
            .collect();
        assert_eq!(slots, declared, "{}", manifest.id);
        for row in listed {
            assert_eq!(manifest.default_enabled, row.unedited, "{}", manifest.id);
        }
    }
    // The table's own numbers rise, each once, so its order is the numbers' order.
    let numbers: Vec<f32> = rows
        .iter()
        .map(|row| {
            let number = row.slot.rsplit(' ').next().unwrap_or_default();
            number
                .parse()
                .unwrap_or_else(|_| panic!("{}: {}", row.id, row.slot))
        })
        .collect();
    assert!(
        numbers.windows(2).all(|pair| pair[0] < pair[1]),
        "{numbers:?}"
    );
}

#[test]
fn slots_are_unique_and_their_numbers_rise_with_the_stages() {
    for pair in OPERATIONS.windows(2) {
        let (a, b) = (pair[0].manifest(), pair[1].manifest());
        assert!(
            a.slot.pipeline_order(&b.slot).is_lt() && a.slot.order < b.slot.order,
            "{} ({}) comes before {} ({})",
            a.id,
            a.slot,
            b.id,
            b.slot
        );
    }
}

#[test]
fn a_second_slot_is_after_the_tone_mappers_in_its_first_s_stage_and_shares_no_number() {
    let firsts = OPERATIONS.iter().map(|operation| operation.manifest().slot);
    let seconds = OPERATIONS
        .iter()
        .filter_map(|operation| operation.manifest().second_slot);
    let mut numbers: Vec<f32> = firsts.chain(seconds).map(|slot| slot.order).collect();
    numbers.sort_by(f32::total_cmp);
    assert!(
        numbers.windows(2).all(|pair| pair[0] < pair[1]),
        "{numbers:?}"
    );
    // The last tone mapper, Dynamic range's last method (decision 151).
    let filmic = apertrust_operations::operation("filmicrgb").expect("filmic rgb is built");
    for operation in OPERATIONS {
        let manifest = operation.manifest();
        let Some(second) = manifest.second_slot else {
            continue;
        };
        assert_eq!(second.stage, manifest.slot.stage, "{}", manifest.id);
        assert!(
            second.pipeline_order(&filmic.manifest().slot).is_gt(),
            "{} ({second}) comes before filmic rgb",
            manifest.id
        );
    }
}

#[test]
fn the_kernels_are_the_operations_in_their_order() {
    let kernels: Vec<&str> = KERNELS.iter().map(|kernel| kernel.name).collect();
    let operations: Vec<&str> = OPERATIONS
        .iter()
        .map(|operation| operation.kernel().name)
        .collect();
    assert_eq!(kernels, operations);
}
