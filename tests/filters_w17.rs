//! Wave-17 filter conformance: `/CCITTFaxDecode` as the terminal stage of a
//! filter chain (`7.4.6`), after an ASCIIHex byte filter.

use pdf2::{Document, Object, ObjectId};

const FAX_CHAINED: &[u8] = include_bytes!("fixtures/fax-chained.pdf");

#[test]
fn a_terminal_fax_decoder_runs_after_the_byte_filters() {
    let document = Document::open(FAX_CHAINED.to_vec()).expect("open");
    let Object::Stream(stream) = document.get_object(ObjectId::new(5, 0)).expect("image") else {
        panic!("image XObject is a stream");
    };
    let decoded = document.decode_stream(&stream).expect("decode chain");
    assert_eq!(decoded, vec![0xFF_u8; 8], "eight all-white 8-column rows");
}
