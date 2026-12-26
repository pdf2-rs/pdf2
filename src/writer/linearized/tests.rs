//! Boundary tests for linearized layout arithmetic.

use super::{HintData, HintGroup, HintPage, checked_add, hints};
use crate::Error;

#[test]
fn address_addition_overflow_is_refused() {
    assert_eq!(checked_add(2, 3).expect("small sum"), 5);
    assert!(matches!(
        checked_add(usize::MAX, 1),
        Err(Error::Unsupported {
            what: "linearized output exceeds addressable offsets"
        })
    ));
}

#[cfg(target_pointer_width = "64")]
#[test]
fn hint_offsets_above_32_bits_are_refused() {
    let data = HintData {
        pages: vec![HintPage {
            offset: usize::MAX,
            length: 1,
            objects: 1,
            content_offset: 0,
            content_length: 1,
            shared: Vec::new(),
        }],
        groups: vec![HintGroup {
            length: 1,
            objects: 1,
        }],
        first_groups: 1,
        first_shared_number: 0,
        first_shared_offset: 0,
    };
    assert!(matches!(
        hints::build(&data),
        Err(Error::Unsupported {
            what: "a linearized hint offset or length above 32 bits"
        })
    ));
}
