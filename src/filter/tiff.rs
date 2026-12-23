//! TIFF Predictor 2 (`7.4.4.4`): horizontal differencing at every sample depth.

use crate::error::{Error, Result};

fn malformed() -> Error {
    Error::Malformed {
        what: "TIFF predictor needs 1, 2, 4, 8 or 16 bits per component",
        offset: None,
    }
}

/// The TIFF sample depth a predictor may state.
pub(super) fn valid_bits(bits: u8) -> bool {
    matches!(bits, 1 | 2 | 4 | 8 | 16)
}

/// Bytes in one row of `columns` pixels, `colors` components at `bits` each.
pub(super) fn row_bytes(columns: usize, colors: usize, bits: u8) -> Result<usize> {
    if !valid_bits(bits) {
        return Err(malformed());
    }
    Ok((columns * colors * usize::from(bits)).div_ceil(8))
}

/// Undo horizontal differencing on one row in place: each sample adds the
/// sample `colors` positions before it, modulo `2^bits`.
pub(super) fn difference_row(
    row: &mut [u8],
    columns: usize,
    colors: usize,
    bits: u8,
) -> Result<()> {
    if !valid_bits(bits) {
        return Err(malformed());
    }
    let colors = colors.max(1);
    let samples = columns.max(1) * colors;
    match bits {
        8 => super::horizontal_difference_in_place(row, colors),
        16 => {
            for index in colors..samples {
                let at = index * 2;
                let before = (index - colors) * 2;
                if at + 1 >= row.len() || before + 1 >= row.len() {
                    break;
                }
                let current = u16::from_be_bytes([row[at], row[at + 1]]);
                let previous = u16::from_be_bytes([row[before], row[before + 1]]);
                let sum = current.wrapping_add(previous).to_be_bytes();
                row[at] = sum[0];
                row[at + 1] = sum[1];
            }
        }
        _ => {
            let mask = (1_u8 << bits) - 1;
            let width = u32::from(bits);
            let locate = |index: usize| -> (usize, u32) {
                let bit = index * usize::from(bits);
                (bit / 8, 8 - width - (bit % 8) as u32)
            };
            for index in colors..samples {
                let (byte, at) = locate(index);
                let (previous_byte, previous_at) = locate(index - colors);
                if byte >= row.len() || previous_byte >= row.len() {
                    break;
                }
                let current = (row[byte] >> at) & mask;
                let previous = (row[previous_byte] >> previous_at) & mask;
                let value = current.wrapping_add(previous) & mask;
                row[byte] = (row[byte] & !(mask << at)) | (value << at);
            }
        }
    }
    Ok(())
}
