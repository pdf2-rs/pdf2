//! Feature-dependent RGB expectations measured on 2026-12-26.
//!
//! Managed values come from CGATS001Compat-v2-micro.icc, SHA-256
//! 73e1ba37d2bad5bab2a964f40a9eed96209666efc067c3322626214bbef234a0.
//! Default values retain the original naive DeviceCMYK arithmetic.

#![allow(dead_code)] // Each integration-test crate uses a different subset.

#[cfg(not(feature = "icc-default-cmyk"))]
pub const CYAN: [u8; 3] = [0, 255, 255];
#[cfg(feature = "icc-default-cmyk")]
pub const CYAN: [u8; 3] = [0, 174, 239];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const RED: [u8; 3] = [255, 0, 0];
#[cfg(feature = "icc-default-cmyk")]
pub const RED: [u8; 3] = [237, 28, 36];

/// Black from the K-only DCT quadrant and the DeviceCMYK initial value.
#[cfg(not(feature = "icc-default-cmyk"))]
pub const BLACK: [u8; 3] = [0, 0, 0];
#[cfg(feature = "icc-default-cmyk")]
pub const BLACK: [u8; 3] = [35, 31, 32];

/// The calibration page's rich-black cell is unchanged by this profile.
pub const CALIBRATION_BLACK: [u8; 3] = [0, 0, 0];
pub const WHITE: [u8; 3] = [255, 255, 255];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const HALF_K: [u8; 3] = [128, 128, 128];
#[cfg(feature = "icc-default-cmyk")]
pub const HALF_K: [u8; 3] = [147, 149, 151];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const YCCK_GREEN: [u8; 3] = [0, 255, 0];
#[cfg(feature = "icc-default-cmyk")]
pub const YCCK_GREEN: [u8; 3] = [0, 166, 81];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const YCCK_BLUE: [u8; 3] = [0, 0, 255];
#[cfg(feature = "icc-default-cmyk")]
pub const YCCK_BLUE: [u8; 3] = [46, 48, 146];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const DEVICE_HALF: [u8; 3] = [64, 64, 64];
#[cfg(feature = "icc-default-cmyk")]
pub const DEVICE_HALF: [u8; 3] = [82, 73, 71];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const SEPARATION_MIDDLE: [u8; 3] = [255, 128, 128];
#[cfg(feature = "icc-default-cmyk")]
pub const SEPARATION_MIDDLE: [u8; 3] = [247, 150, 121];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const SEPARATION_FULL: [u8; 3] = [255, 8, 8];
#[cfg(feature = "icc-default-cmyk")]
pub const SEPARATION_FULL: [u8; 3] = [238, 39, 39];

#[cfg(not(feature = "icc-default-cmyk"))]
pub const FALLBACK_SWATCH: [u8; 3] = [138, 122, 107];
#[cfg(feature = "icc-default-cmyk")]
pub const FALLBACK_SWATCH: [u8; 3] = [150, 134, 119];

pub const fn opaque(rgb: [u8; 3]) -> [u8; 4] {
    [rgb[0], rgb[1], rgb[2], 255]
}
