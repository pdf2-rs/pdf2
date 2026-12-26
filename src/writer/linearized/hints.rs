//! Binary page-offset and shared-object hint tables (Annex F.4).

use alloc::vec::Vec;

use crate::error::{Error, Result};

use super::HintData;

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    byte: u8,
    used: u32,
}

impl Bits {
    fn put(&mut self, value: u64, width: u32) {
        for shift in (0..width).rev() {
            self.byte = (self.byte << 1) | u8::from((value >> shift) & 1 != 0);
            self.used += 1;
            if self.used == 8 {
                self.bytes.push(self.byte);
                self.byte = 0;
                self.used = 0;
            }
        }
    }

    fn align(&mut self) {
        if self.used != 0 {
            self.put(0, 8 - self.used);
        }
    }

    fn column(&mut self, values: impl IntoIterator<Item = u64>, width: u32) {
        for value in values {
            self.put(value, width);
        }
        self.align();
    }
}

fn width(value: u64) -> u32 {
    u64::BITS - value.leading_zeros()
}

fn span(values: &[u64]) -> (u64, u32) {
    let min = values.iter().copied().min().unwrap_or(0);
    let max = values.iter().copied().max().unwrap_or(0);
    (min, width(max - min))
}

fn u32_value(value: usize) -> Result<u64> {
    u32::try_from(value)
        .map(u64::from)
        .map_err(|_| Error::Unsupported {
            what: "a linearized hint offset or length above 32 bits",
        })
}

/// Encode both required tables, returning the stream bytes and `/S` offset.
pub(super) fn build(data: &HintData) -> Result<(Vec<u8>, usize)> {
    let counts = data
        .pages
        .iter()
        .map(|page| u32_value(page.objects))
        .collect::<Result<Vec<_>>>()?;
    let lengths = data
        .pages
        .iter()
        .map(|page| u32_value(page.length))
        .collect::<Result<Vec<_>>>()?;
    let content_offsets = data
        .pages
        .iter()
        .map(|page| u32_value(page.content_offset))
        .collect::<Result<Vec<_>>>()?;
    let content_lengths = data
        .pages
        .iter()
        .map(|page| u32_value(page.content_length))
        .collect::<Result<Vec<_>>>()?;
    let shared_counts = data
        .pages
        .iter()
        .map(|page| u32_value(page.shared.len()))
        .collect::<Result<Vec<_>>>()?;
    let (min_count, count_bits) = span(&counts);
    let (min_length, length_bits) = span(&lengths);
    let (min_content_offset, content_offset_bits) = span(&content_offsets);
    let (min_content_length, content_length_bits) = span(&content_lengths);
    let max_shared = shared_counts.iter().copied().max().unwrap_or(0);
    let shared_count_bits = width(max_shared);
    let greatest_id = data
        .pages
        .iter()
        .flat_map(|page| page.shared.iter())
        .copied()
        .max()
        .unwrap_or(0);
    let id_bits = width(u64::from(greatest_id));

    let mut bits = Bits::default();
    bits.put(min_count, 32);
    bits.put(u32_value(data.pages[0].offset)?, 32);
    bits.put(u64::from(count_bits), 16);
    bits.put(min_length, 32);
    bits.put(u64::from(length_bits), 16);
    bits.put(min_content_offset, 32);
    bits.put(u64::from(content_offset_bits), 16);
    bits.put(min_content_length, 32);
    bits.put(u64::from(content_length_bits), 16);
    bits.put(u64::from(shared_count_bits), 16);
    bits.put(u64::from(id_bits), 16);
    // Planning accepts only shares used by content operators. Zero over a
    // denominator of one covers the entire content stream; all non-content
    // shares are refused rather than being assigned a false position.
    bits.put(0, 16); // Numerator width.
    bits.put(1, 16); // Denominator.
    bits.column(counts.iter().map(|value| value - min_count), count_bits);
    bits.column(lengths.iter().map(|value| value - min_length), length_bits);
    bits.column(shared_counts.iter().copied(), shared_count_bits);
    bits.column(
        data.pages
            .iter()
            .flat_map(|page| page.shared.iter())
            .map(|id| u64::from(*id)),
        id_bits,
    );
    bits.column(core::iter::empty(), 0); // All accepted numerators are zero.
    bits.column(
        content_offsets
            .iter()
            .map(|value| value - min_content_offset),
        content_offset_bits,
    );
    bits.column(
        content_lengths
            .iter()
            .map(|value| value - min_content_length),
        content_length_bits,
    );

    let shared_at = bits.bytes.len();
    let group_lengths = data
        .groups
        .iter()
        .map(|group| u32_value(group.length))
        .collect::<Result<Vec<_>>>()?;
    let group_objects = data
        .groups
        .iter()
        .map(|group| u32_value(group.objects - 1))
        .collect::<Result<Vec<_>>>()?;
    let group_object_bits = width(group_objects.iter().copied().max().unwrap_or(0));
    let (min_group, group_bits) = span(&group_lengths);
    bits.put(u64::from(data.first_shared_number), 32);
    bits.put(u32_value(data.first_shared_offset)?, 32);
    bits.put(u32_value(data.first_groups)?, 32);
    bits.put(u32_value(data.groups.len())?, 32);
    bits.put(u64::from(group_object_bits), 16);
    bits.put(min_group, 32);
    bits.put(u64::from(group_bits), 16);
    bits.column(
        group_lengths.iter().map(|value| value - min_group),
        group_bits,
    );
    bits.column(core::iter::repeat_n(0, data.groups.len()), 1); // No MD5s.
    bits.column(group_objects, group_object_bits);
    Ok((bits.bytes, shared_at))
}
