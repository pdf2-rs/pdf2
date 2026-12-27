//! JPX `/DecodeParms /SMaskInData` (`7.4.9`): the codestream's alpha channel
//! becomes the image's soft mask. Value 0 (or absent) keeps the old refusal,
//! 1 uses straight alpha, and 2 un-premultiplies the colour samples.

use crate::canvas::Color;
use crate::{Error, Result};
use pdf2::{Dictionary, Document, Object};

/// The `/SMaskInData` value from `/DecodeParms`, defaulting to 0.
pub(super) fn mode(document: &Document, dict: &Dictionary) -> Result<u8> {
    let Some(value) = dict.get(b"DecodeParms") else {
        return Ok(0);
    };
    let parms = resolve(document, value)?;
    let parms = match parms {
        Object::Dictionary(parms) => parms,
        Object::Array(items) => {
            let mut found = None;
            for item in &items {
                if let Object::Dictionary(parms) = resolve(document, item)? {
                    found = Some(parms);
                    break;
                }
            }
            match found {
                Some(parms) => parms,
                None => return Ok(0),
            }
        }
        _ => return Ok(0),
    };
    let Some(value) = parms.get(b"SMaskInData") else {
        return Ok(0);
    };
    let value = resolve(document, value)?;
    match value.as_integer() {
        Some(value) if (0..=2).contains(&value) => Ok(u8::try_from(value).unwrap_or(0)),
        _ => Err(Error::malformed("/SMaskInData must be 0, 1 or 2")),
    }
}

fn resolve(document: &Document, object: &Object) -> Result<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id),
        other => Ok(other.clone()),
    }
}

/// Convert the walker's selected device space into the image decoder's space.
#[cfg(feature = "icc-default-cmyk")]
pub(super) fn from_shading_space(space: crate::shading::Space) -> super::ColourSpace {
    use crate::shading::Space;
    match space {
        Space::Gray => super::ColourSpace::Gray,
        Space::Rgb => super::ColourSpace::Rgb,
        Space::Cmyk => super::ColourSpace::Cmyk,
        Space::CalGray(cal) => super::ColourSpace::CalGray(cal),
        Space::CalRgb(cal) => super::ColourSpace::CalRgb(cal),
        Space::Lab { white, range } => super::ColourSpace::Lab { white, range },
        #[cfg(feature = "icc")]
        Space::Icc(profile) => super::ColourSpace::Icc { profile },
        other @ (Space::Separation { .. }
        | Space::DeviceN { .. }
        | Space::Indexed { .. }
        | Space::Pattern) => super::ColourSpace::Tint(other),
    }
}

/// Decoded RGB pixels and, when present, their alpha soft mask.
pub(super) type JpxPixels = (Vec<[u8; 3]>, Option<Vec<u8>>);

/// Turn interleaved JPX samples (colour channels then alpha) into RGB pixels
/// and, when `has_alpha` and the mode enables it, the alpha soft mask.
pub(super) fn pixels(
    samples: &[u8],
    components: usize,
    cells: usize,
    has_alpha: bool,
    mode: u8,
    colours: Option<&super::ColourSpace>,
) -> Result<JpxPixels> {
    let channels = components + usize::from(has_alpha);
    let needed = cells
        .checked_mul(channels)
        .ok_or_else(|| Error::malformed("/JPXDecode image dimensions overflow"))?;
    if samples.len() < needed {
        return Err(Error::malformed(
            "/JPXDecode payload is shorter than its header",
        ));
    }
    let keep_alpha = has_alpha && mode != 0;
    let mut pixels = Vec::with_capacity(cells);
    let mut alphas = if keep_alpha {
        Vec::with_capacity(cells)
    } else {
        Vec::new()
    };
    let mut scratch = crate::shading::ColorScratch::default();
    for chunk in samples[..needed].chunks_exact(channels) {
        let mut colour = [0_u8; 4];
        colour[..components].copy_from_slice(&chunk[..components]);
        let alpha = if has_alpha { chunk[components] } else { 255 };
        if has_alpha && mode == 2 {
            if alpha == 0 {
                colour[..components].fill(0);
            } else if alpha < 255 {
                for byte in &mut colour[..components] {
                    *byte = u8::try_from((u32::from(*byte) * 255 / u32::from(alpha)).min(255))
                        .unwrap_or(255);
                }
            }
        }
        let sample = |byte: u8| f64::from(byte) / 255.0;
        let colour = match components {
            1 => {
                let grey = sample(colour[0]);
                Color::rgb(grey, grey, grey)
            }
            4 => {
                let ink = [
                    sample(colour[0]),
                    sample(colour[1]),
                    sample(colour[2]),
                    sample(colour[3]),
                ];
                match colours {
                    Some(colours) if colours.components() == 4 => {
                        super::colour_at(colours, &ink, &mut scratch)
                    }
                    _ => Color::from_cmyk(ink[0], ink[1], ink[2], ink[3]),
                }
            }
            _ => Color::rgb(sample(colour[0]), sample(colour[1]), sample(colour[2])),
        };
        pixels.push(colour.to_bytes());
        if keep_alpha {
            alphas.push(alpha);
        }
    }
    Ok((pixels, keep_alpha.then_some(alphas)))
}

#[cfg(all(test, feature = "icc-default-cmyk"))]
mod tests {
    use super::*;

    #[test]
    fn direct_cmyk_samples_use_the_selected_profile() {
        let samples = [26, 51, 76, 102, 128];
        let profile = crate::icc::bundled_cmyk().expect("bundled profile");
        let colours = super::super::ColourSpace::Icc {
            profile: std::rc::Rc::clone(&profile),
        };
        let (managed, alpha) =
            pixels(&samples, 4, 1, true, 1, Some(&colours)).expect("managed JPX");
        let expected = profile
            .color(&[26.0 / 255.0, 51.0 / 255.0, 76.0 / 255.0, 102.0 / 255.0])
            .to_bytes();
        assert_eq!(managed, vec![expected]);
        assert_eq!(alpha, Some(vec![128]));

        let (naive, _) = pixels(&samples, 4, 1, true, 1, None).expect("naive JPX");
        let expected =
            Color::from_cmyk(26.0 / 255.0, 51.0 / 255.0, 76.0 / 255.0, 102.0 / 255.0).to_bytes();
        assert_eq!(naive, vec![expected]);
        assert_ne!(managed, naive);
    }
}
