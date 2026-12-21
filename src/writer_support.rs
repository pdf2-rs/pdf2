//! Serialization helpers shared by the plain and encrypted writers.
//!
//! The plain writer (`src/writer.rs`) and the new-document encryption path
//! (`src/write_encryption_save.rs`) emit the same object streams, streams and
//! cross-reference rows; keeping the byte-level helpers here means the two
//! paths cannot drift apart.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::object::{Object, Stream};
use crate::page::Rect;

/// The cross-reference stream field widths: type, offset or object-stream
/// number, generation or index.
pub(crate) const XREF_WIDTHS: [u8; 3] = [1, 4, 2];

/// Serialize a stream as an indirect object, keeping `/Length` in step with
/// the payload regardless of what the dictionary said.
pub(crate) fn write_stream_object(number: u32, stream: &Stream, out: &mut Vec<u8>) {
    let mut dict = stream.dict().clone();
    dict.insert("Length", Object::Integer(stream.data().len() as i64));
    out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
    Object::Dictionary(dict).write_to(out);
    out.extend_from_slice(b"\nstream\n");
    out.extend_from_slice(stream.data());
    out.extend_from_slice(b"\nendstream\nendobj\n");
}

/// Body of an `/ObjStm`: the header pairs followed by the objects themselves.
///
/// Returns the uncompressed data, the length of the header (`/First`) and the
/// object-number-to-index mapping the cross-reference stream needs.
pub(crate) fn pack_object_stream(objects: &[(u32, Object)]) -> (Vec<u8>, usize, Vec<(u32, u32)>) {
    let mut header = String::new();
    let mut body = Vec::new();
    let mut index = Vec::with_capacity(objects.len());
    for (position, (number, object)) in objects.iter().enumerate() {
        header.push_str(&format!("{number} {} ", body.len()));
        object.write_to(&mut body);
        body.push(b' ');
        index.push((*number, position as u32));
    }
    let mut data = header.into_bytes();
    let first = data.len();
    data.extend_from_slice(&body);
    (data, first, index)
}

/// Rows of a `/Type /XRef` stream: one row per object from 0 through `/Size`.
pub(crate) fn xref_rows(
    size: u32,
    xref_number: u32,
    offsets: &alloc::collections::BTreeMap<u32, usize>,
    object_stream_index: &[(u32, u32)],
    object_stream_number: u32,
    xref_offset: usize,
) -> Vec<u8> {
    let mut rows = Vec::with_capacity(size as usize * 7);
    for number in 0..size {
        let (kind, field_two, field_three) = if number == 0 {
            (0_u64, 0_u64, 65_535_u64)
        } else if number == xref_number {
            (1, xref_offset as u64, 0)
        } else if let Some((_, index)) = object_stream_index.iter().find(|(n, _)| *n == number) {
            (2, u64::from(object_stream_number), u64::from(*index))
        } else if let Some(offset) = offsets.get(&number) {
            (1, *offset as u64, 0)
        } else {
            (0, 0, 65_535)
        };
        push_field(&mut rows, kind, XREF_WIDTHS[0]);
        push_field(&mut rows, field_two, XREF_WIDTHS[1]);
        push_field(&mut rows, field_three, XREF_WIDTHS[2]);
    }
    rows
}

fn push_field(out: &mut Vec<u8>, value: u64, width: u8) {
    let bytes = value.to_be_bytes();
    let width = usize::from(width);
    out.extend_from_slice(&bytes[bytes.len() - width..]);
}

/// Compress one stream or object-stream body with zlib-wrapped Deflate.
pub(crate) fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

/// A rectangle as the four-number array PDF expects.
pub(crate) fn rect_object(rect: Rect) -> Object {
    Object::array([
        number_object(rect.x0),
        number_object(rect.y0),
        number_object(rect.x1),
        number_object(rect.y1),
    ])
}

fn number_object(value: f64) -> Object {
    if value.is_finite() && value > -9.0e15 && value < 9.0e15 && value as i64 as f64 == value {
        Object::Integer(value as i64)
    } else if value.is_finite() {
        Object::Real(value)
    } else {
        Object::Integer(0)
    }
}
