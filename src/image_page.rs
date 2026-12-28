//! Image-page authoring shared by [`DocumentBuilder`](crate::DocumentBuilder)
//! and [`MutableDocument`](crate::MutableDocument).
//!
//! An image page places one `/Image` XObject on a new page. RGB8 and Gray8
//! samples are Flate-compressed into the image stream; encoded JPEG bytes are
//! embedded unchanged with `/DCTDecode` and the caller-supplied dimensions.
//! Every refusal happens before the builder or overlay is changed.

use alloc::format;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page::Rect;
use crate::writer_support::deflate;

/// Largest authored image width or height, matching PDF's 16-bit image
/// dictionary fields (§7.4.3).
pub const MAX_IMAGE_DIMENSION: u32 = 65_535;

/// Sample encoding of an authored image page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    /// Three 8-bit components per pixel (`/DeviceRGB`), stored Flate-compressed.
    Rgb8,
    /// One 8-bit luminance sample per pixel (`/DeviceGray`), stored
    /// Flate-compressed.
    Gray8,
    /// Encoded JPEG bytes written unchanged with `/DCTDecode`.
    Jpeg,
}

/// An image to paint on a new page, with its page placement.
///
/// RGB8 and Gray8 data must contain exactly `width × height × 3` or
/// `width × height` bytes. JPEG data is the encoded file and must not be
/// empty; its dimensions are required because the library does not decode
/// JPEG to find them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImagePage<'a> {
    /// How `data` is encoded.
    pub format: ImageFormat,
    /// Image width in samples.
    pub width: u32,
    /// Image height in samples.
    pub height: u32,
    /// RGB8 bytes, Gray8 samples or encoded JPEG bytes.
    pub data: &'a [u8],
    /// Placement rectangle in page user space; `None` fills the page media box.
    pub placement: Option<Rect>,
}

impl<'a> ImagePage<'a> {
    /// An image that fills the page media box.
    pub fn new(format: ImageFormat, width: u32, height: u32, data: &'a [u8]) -> Self {
        Self {
            format,
            width,
            height,
            data,
            placement: None,
        }
    }

    /// Place the image in `rect` (page user-space points) instead of filling
    /// the media box.
    #[must_use]
    pub fn with_placement(mut self, rect: Rect) -> Self {
        self.placement = Some(rect);
        self
    }
}

/// Validate an image page before any object is added.
pub(crate) fn validate(media_box: Rect, image: &ImagePage<'_>) -> Result<()> {
    if !valid_rect(media_box) {
        return Err(Error::malformed(
            "page media box must be finite and positive",
        ));
    }
    if let Some(rect) = image.placement
        && !valid_rect(rect)
    {
        return Err(Error::malformed(
            "image placement rectangle must be finite and positive",
        ));
    }
    if image.width == 0 || image.height == 0 {
        return Err(Error::malformed("image width and height must be positive"));
    }
    if image.width > MAX_IMAGE_DIMENSION || image.height > MAX_IMAGE_DIMENSION {
        return Err(Error::malformed(
            "image width and height must not exceed 65535",
        ));
    }
    let width =
        usize::try_from(image.width).map_err(|_| Error::malformed("image dimensions overflow"))?;
    let height =
        usize::try_from(image.height).map_err(|_| Error::malformed("image dimensions overflow"))?;
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| Error::malformed("image dimensions overflow"))?;
    match image.format {
        ImageFormat::Rgb8 => {
            let expected = pixels
                .checked_mul(3)
                .ok_or_else(|| Error::malformed("image dimensions overflow"))?;
            if image.data.len() != expected {
                return Err(Error::malformed(
                    "RGB image data length must equal width × height × 3",
                ));
            }
        }
        ImageFormat::Gray8 => {
            if image.data.len() != pixels {
                return Err(Error::malformed(
                    "Gray image data length must equal width × height",
                ));
            }
        }
        ImageFormat::Jpeg => {
            if image.data.is_empty() {
                return Err(Error::malformed("JPEG image data must not be empty"));
            }
        }
    }
    Ok(())
}

fn valid_rect(rect: Rect) -> bool {
    rect.x0.is_finite()
        && rect.y0.is_finite()
        && rect.x1.is_finite()
        && rect.y1.is_finite()
        && rect.x1 > rect.x0
        && rect.y1 > rect.y0
}

/// Placement in page user space, defaulting to the media box.
pub(crate) fn placement(media_box: Rect, image: &ImagePage<'_>) -> Rect {
    image.placement.unwrap_or(media_box)
}

/// Content stream that draws `/Im0` across `rect`.
pub(crate) fn content(rect: Rect) -> Vec<u8> {
    format!(
        "q\n{:.4} 0 0 {:.4} {:.4} {:.4} cm\n/Im0 Do\nQ\n",
        rect.width(),
        rect.height(),
        rect.x0,
        rect.y0
    )
    .into_bytes()
}

/// Image XObject stream for `image`.
pub(crate) fn stream(image: &ImagePage<'_>) -> Stream {
    let (filter, colours, data) = match image.format {
        ImageFormat::Rgb8 => ("FlateDecode", "DeviceRGB", deflate(image.data)),
        ImageFormat::Gray8 => ("FlateDecode", "DeviceGray", deflate(image.data)),
        ImageFormat::Jpeg => (
            "DCTDecode",
            jpeg_colour_space(image.data),
            image.data.to_vec(),
        ),
    };
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("XObject"));
    dict.insert("Subtype", Object::name("Image"));
    dict.insert("Width", Object::Integer(i64::from(image.width)));
    dict.insert("Height", Object::Integer(i64::from(image.height)));
    dict.insert("ColorSpace", Object::name(colours));
    dict.insert("BitsPerComponent", Object::Integer(8));
    dict.insert("Filter", Object::name(filter));
    dict.insert("Length", Object::Integer(data.len() as i64));
    Stream::new(dict, data)
}

/// Page resources naming the image as `/Im0`.
pub(crate) fn resources(image_id: ObjectId) -> Dictionary {
    let mut xobjects = Dictionary::new();
    xobjects.insert("Im0", Object::reference(image_id));
    let mut resources = Dictionary::new();
    resources.insert("XObject", Object::Dictionary(xobjects));
    resources
}

/// The `/ColorSpace` for a `/DCTDecode` stream, from its SOF component count.
///
/// A JPEG carries its colour model in the first Start-Of-Frame segment:
/// one component is gray, three are RGB and four are CMYK. Bytes without a
/// readable frame fall back to `/DeviceRGB`.
fn jpeg_colour_space(data: &[u8]) -> &'static str {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return "DeviceRGB";
    }
    let mut index = 2;
    while index + 1 < data.len() {
        if data[index] != 0xFF {
            index += 1;
            continue;
        }
        let mut marker = data[index + 1];
        let mut next = index + 2;
        while marker == 0xFF && next < data.len() {
            marker = data[next];
            next += 1;
        }
        index = next;
        if marker == 0x01 || marker == 0xD8 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if index + 2 > data.len() {
            break;
        }
        let length = usize::from(u16::from_be_bytes([data[index], data[index + 1]]));
        if length < 2 || index.checked_add(length).is_none_or(|end| end > data.len()) {
            break;
        }
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof && length >= 8 {
            return match data[index + 7] {
                1 => "DeviceGray",
                3 => "DeviceRGB",
                4 => "DeviceCMYK",
                _ => "DeviceRGB",
            };
        }
        index += length;
    }
    "DeviceRGB"
}

#[cfg(test)]
mod tests {
    use super::jpeg_colour_space;

    fn frame(components: u8) -> alloc::vec::Vec<u8> {
        let length = 8_u16 + 3 * u16::from(components);
        let mut out = alloc::vec![0xFF, 0xD8, 0xFF, 0xC0];
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(&[8, 0, 1, 0, 1, components]);
        out.extend(core::iter::repeat_n(0_u8, usize::from(components) * 3));
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    #[test]
    fn jpeg_frames_select_the_matching_colour_space() {
        assert_eq!(jpeg_colour_space(&frame(1)), "DeviceGray");
        assert_eq!(jpeg_colour_space(&frame(3)), "DeviceRGB");
        assert_eq!(jpeg_colour_space(&frame(4)), "DeviceCMYK");
        assert_eq!(jpeg_colour_space(b"not a jpeg"), "DeviceRGB");
        assert_eq!(jpeg_colour_space(&[0xFF, 0xD8, 0xFF]), "DeviceRGB");
    }
}
