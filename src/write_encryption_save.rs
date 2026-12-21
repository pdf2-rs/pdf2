//! Saving a [`DocumentBuilder`] with `/V 5 /R 6` encryption (§7.6, §7.5.8).
//!
//! Mirrors the plain writer in `src/writer.rs` — the same `%PDF-2.0` header,
//! `/ObjStm` of non-stream objects, top-level streams and `/Type /XRef`
//! cross-reference stream — and adds the three things §7.6.1 requires of an
//! encrypted file:
//!
//! - the `/Encrypt` dictionary is an ordinary indirect object, left in the
//!   clear and referenced from the xref stream dictionary (the PDF 2.0 trailer);
//! - every top-level stream's dictionary strings and payload are encrypted,
//!   and the `/ObjStm` payload itself is encrypted as a stream — the objects
//!   inside it keep their plaintext form because a reader decrypts the object
//!   stream before parsing it;
//! - the xref stream and the trailer `/ID` array stay in the clear.
//!
//! The object stream's `/FlateDecode` compression happens before encryption, so
//! a reader decrypts and then inflates, exactly as §7.6.1 orders.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use sha2::{Digest, Sha256};

use crate::edit::fingerprint;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};
use crate::write_encryption::WriteEncryption;
use crate::writer::XMP_PACKET;
use crate::writer_support::{
    XREF_WIDTHS, deflate, pack_object_stream, write_stream_object, xref_rows,
};

/// Serialize a builder's objects as an encrypted PDF 2.0 file.
pub(crate) fn save(
    source_objects: &BTreeMap<u32, Object>,
    next_number: u32,
    catalog_number: u32,
    metadata: Option<&[u8]>,
    info: Option<u32>,
    encryption: &WriteEncryption,
) -> Result<Vec<u8>> {
    let mut objects = source_objects.clone();
    let mut next_number = next_number;

    // The catalog always gains an XMP metadata stream, as in the plain writer.
    let metadata_number = next_number;
    next_number += 1;
    let xmp = match metadata {
        Some(xmp) => xmp.to_vec(),
        None => XMP_PACKET.as_bytes().to_vec(),
    };
    let mut metadata_dict = Dictionary::new();
    metadata_dict.insert("Type", Object::name("Metadata"));
    metadata_dict.insert("Subtype", Object::name("XML"));
    objects.insert(
        metadata_number,
        Object::Stream(Stream::new(metadata_dict, xmp)),
    );
    match objects.get_mut(&catalog_number) {
        Some(Object::Dictionary(catalog)) => {
            catalog.insert(
                "Metadata",
                Object::reference(ObjectId::new(metadata_number, 0)),
            );
        }
        _ => {
            return Err(Error::Malformed {
                what: "the catalog object was removed from the document",
                offset: None,
            });
        }
    }

    // The plaintext graph fixes the derived salts and file key before any
    // object is encrypted.
    let document_id = document_fingerprint(&objects);
    let prepared = encryption.prepare(&document_id)?;
    let encrypt_number = next_number;
    next_number += 1;

    // Streams cannot live inside an object stream, everything else can.
    let mut top_level_streams: Vec<(u32, Stream)> = Vec::new();
    let mut compressed: Vec<(u32, Object)> = Vec::new();
    for (number, object) in objects {
        match object {
            Object::Stream(stream) => top_level_streams.push((number, stream)),
            other => compressed.push((number, other)),
        }
    }

    let object_stream_number = next_number;
    next_number += 1;
    let (object_stream_data, object_stream_first, object_stream_index) =
        pack_object_stream(&compressed);
    let mut object_stream_dict = Dictionary::new();
    object_stream_dict.insert("Type", Object::name("ObjStm"));
    object_stream_dict.insert("N", Object::Integer(compressed.len() as i64));
    object_stream_dict.insert("First", Object::Integer(object_stream_first as i64));
    object_stream_dict.insert("Filter", Object::name("FlateDecode"));
    let object_stream = Stream::new(object_stream_dict, deflate(&object_stream_data));

    let mut encryptor = prepared.encryptor();
    let mut top_level: Vec<(u32, Stream)> = Vec::with_capacity(top_level_streams.len() + 1);
    for (number, stream) in top_level_streams {
        let encrypted = encryptor.encrypt_stream(&stream, ObjectId::new(number, 0))?;
        top_level.push((number, encrypted));
    }
    let encrypted_object_stream =
        encryptor.encrypt_stream(&object_stream, ObjectId::new(object_stream_number, 0))?;
    top_level.push((object_stream_number, encrypted_object_stream));
    top_level.sort_by_key(|(number, _)| *number);

    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-2.0\n");
    out.extend_from_slice(b"%\xE2\xE3\xCF\xD3\n");

    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    for (number, stream) in &top_level {
        offsets.insert(*number, out.len());
        write_stream_object(*number, stream, &mut out);
    }

    // The encryption dictionary is never encrypted and holds no ciphertext.
    offsets.insert(encrypt_number, out.len());
    out.extend_from_slice(format!("{encrypt_number} 0 obj\n").as_bytes());
    Object::Dictionary(prepared.dictionary()).write_to(&mut out);
    out.extend_from_slice(b"\nendobj\n");

    let xref_number = next_number;
    let size = xref_number + 1;
    let xref_offset = out.len();
    let rows = xref_rows(
        size,
        xref_number,
        &offsets,
        &object_stream_index,
        object_stream_number,
        xref_offset,
    );
    let compressed_rows = deflate(&rows);
    let mut xref_dict = Dictionary::new();
    xref_dict.insert("Type", Object::name("XRef"));
    xref_dict.insert("Size", Object::Integer(i64::from(size)));
    xref_dict.insert(
        "W",
        Object::array([
            Object::Integer(i64::from(XREF_WIDTHS[0])),
            Object::Integer(i64::from(XREF_WIDTHS[1])),
            Object::Integer(i64::from(XREF_WIDTHS[2])),
        ]),
    );
    xref_dict.insert("Filter", Object::name("FlateDecode"));
    xref_dict.insert("Root", Object::reference(ObjectId::new(catalog_number, 0)));
    if let Some(info) = info {
        xref_dict.insert("Info", Object::reference(ObjectId::new(info, 0)));
    }
    xref_dict.insert(
        "Encrypt",
        Object::reference(ObjectId::new(encrypt_number, 0)),
    );
    let permanent = fingerprint(b"pdf2-new-document");
    let changing = fingerprint(&out);
    xref_dict.insert(
        "ID",
        Object::array([
            Object::String(PdfString::hex(permanent.to_vec())),
            Object::String(PdfString::hex(changing.to_vec())),
        ]),
    );
    let xref_stream = Stream::new(xref_dict, compressed_rows);
    write_stream_object(xref_number, &xref_stream, &mut out);

    out.extend_from_slice(format!("startxref\n{xref_offset}\n%%EOF\n").as_bytes());
    Ok(out)
}

/// SHA-256 over the plaintext object graph in object-number order.
fn document_fingerprint(objects: &BTreeMap<u32, Object>) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"pdf2-write-document-fingerprint-v1");
    let mut buffer = Vec::new();
    for (number, object) in objects {
        buffer.clear();
        object.write_to(&mut buffer);
        hash.update(number.to_le_bytes());
        hash.update((buffer.len() as u64).to_le_bytes());
        hash.update(&buffer);
    }
    let digest = hash.finalize();
    let mut out = [0_u8; 32];
    out.copy_from_slice(&digest);
    out
}
