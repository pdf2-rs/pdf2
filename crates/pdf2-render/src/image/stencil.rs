//! Stream `/Mask` stencils (`8.9.6.3`): a one-bit image XObject with no colour.

use super::{Image, resolve};
use crate::Result;
use pdf2::{Document, Object, Stream};

impl Image {
    /// Decode a stream `/Mask` stencil (`8.9.6.3`).
    ///
    /// A stencil stream is an image XObject with one bit per sample and no
    /// colour; writers state that either as `/ImageMask true` or by omitting
    /// `/ColorSpace`. The ordinary colour-image path needs a colour space, so
    /// such a stencil is viewed as the 1-bit DeviceGray image it is: a black
    /// sample hides the image and a white one shows it.
    pub(super) fn stencil_image(
        document: &Document,
        mask: &Object,
        target: Option<(u32, u32)>,
        depth: usize,
    ) -> Result<Option<Self>> {
        let (stream, id) = match mask {
            Object::Reference(id) => (document.stream(*id)?, Some(*id)),
            Object::Stream(stream) => (stream.clone(), None),
            _ => return Ok(None),
        };
        let dict = stream.dict();
        let image_mask = matches!(
            resolve(document, dict.get(b"ImageMask"))?,
            Object::Boolean(true)
        );
        let bits = resolve(document, dict.get(b"BitsPerComponent"))?
            .as_integer()
            .unwrap_or(1);
        if image_mask || (dict.get(b"ColorSpace").is_none() && bits == 1) {
            let mut patched = dict.clone();
            patched.remove(b"ImageMask");
            patched.insert(b"ColorSpace".to_vec(), Object::Name(b"DeviceGray".to_vec()));
            let view = Stream::new(patched, stream.data().to_vec());
            return Self::from_stream_with_target(
                document,
                &view,
                id,
                target,
                depth + 1,
                None,
                None,
            )
            .map(Some);
        }
        Self::from_stream_with_target(document, &stream, id, target, depth + 1, None, None)
            .map(Some)
    }
}
