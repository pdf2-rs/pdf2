//! Colour-key masks (`8.9.6.4`): samples whose every component falls in the
//! key's inclusive range, **before** `/Decode`, are not painted.

use pdf2::Object;

use crate::{Error, Result};

/// A colour key (`8.9.6.4`).
///
/// The clause's ranges are inclusive: `colorkeymask.pdf` writes `min == max` for
/// the red it wants hidden, which an exclusive reading would never mask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ColourKey {
    min: [u16; 4],
    max: [u16; 4],
    extra: Vec<(u16, u16)>,
    pub(super) components: usize,
}

impl ColourKey {
    /// Read a `/Mask` array: `2 × n` integers in `0 … 2^bits − 1`, mapped onto
    /// the byte values 1/2/4-bit samples are widened to or kept as 16-bit
    /// integers for 16-bit samples.
    pub(super) fn parse(items: &[Object], components: usize, bits: i64) -> Result<Self> {
        let expected = components
            .checked_mul(2)
            .ok_or_else(|| Error::malformed("a /Mask with an overflowing component count"))?;
        if items.len() != expected {
            return Err(Error::malformed(
                "a /Mask whose length is not twice the image's component count",
            ));
        }
        let max_sample = if bits == 16 {
            65535_u32
        } else {
            (1_u32 << bits) - 1
        };
        let limit = f64::from(max_sample);
        let scale = if bits == 16 { 1.0 } else { 255.0 / limit };
        let mut min = [0_u16; 4];
        let mut max = [0_u16; 4];
        let mut extra = Vec::new();
        if components > 4 {
            extra.resize(components - 4, (0_u16, 0_u16));
        }
        for slot in 0..components {
            let low = items[slot * 2].as_real().unwrap_or(-1.0);
            let high = items[slot * 2 + 1].as_real().unwrap_or(-1.0);
            if !(0.0..=limit).contains(&low) || !(0.0..=limit).contains(&high) {
                return Err(Error::malformed("a /Mask value outside the sample range"));
            }
            let low = (low * scale).round() as u16;
            let high = (high * scale).round() as u16;
            if slot < 4 {
                min[slot] = low;
                max[slot] = high;
            } else {
                extra[slot - 4] = (low, high);
            }
        }
        Ok(Self {
            min,
            max,
            extra,
            components,
        })
    }

    /// The inclusive sample range of one component.
    fn bounds(&self, slot: usize) -> (u16, u16) {
        if slot < 4 {
            (self.min[slot], self.max[slot])
        } else {
            self.extra[slot - 4]
        }
    }

    /// Whether an 8-bit sample falls inside the key on every component.
    pub(super) fn masks(&self, sample: &[u8]) -> bool {
        sample
            .iter()
            .take(self.components)
            .enumerate()
            .all(|(slot, byte)| {
                let (min, max) = self.bounds(slot);
                (min..=max).contains(&u16::from(*byte))
            })
    }

    /// Whether a big-endian 16-bit sample falls inside the key on every component.
    pub(super) fn masks_16(&self, sample: &[u8]) -> bool {
        (0..self.components).all(|slot| {
            let value = u16::from_be_bytes([sample[slot * 2], sample[slot * 2 + 1]]);
            let (min, max) = self.bounds(slot);
            (min..=max).contains(&value)
        })
    }
}
