//! TIFF Predictor 2 (`/Predictor 2`) at every sample depth (`7.4.4.4`).

use pdf2::filter::{decode_filter, decode_rows_with_limit};
use pdf2::{Dictionary, Filter, FilterSpec, Object};

fn parms(colors: i64, bits: i64, columns: i64) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Predictor", Object::Integer(2));
    dict.insert("Colors", Object::Integer(colors));
    dict.insert("BitsPerComponent", Object::Integer(bits));
    dict.insert("Columns", Object::Integer(columns));
    dict
}

fn zlib(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn decode(encoded: &[u8], dict: &Dictionary) -> Vec<u8> {
    decode_filter(Filter::FlateDecode, &zlib(encoded), Some(dict)).expect("decode")
}

#[test]
fn tiff_predictor_undoes_four_bit_and_two_bit_packed_rows() {
    // 4-bit grey, four samples: differenced 1,1,1,1 -> 0x11 0x11.
    assert_eq!(
        decode(&[0x11, 0x11], &parms(1, 4, 4)),
        vec![0x12, 0x34],
        "4-bit samples unpack, add, and repack"
    );
    // 2-bit RGB (3 components), two pixels, four padding bits: differenced
    // 1,2,3,3,3,3 -> 0x6F 0xF0.
    assert_eq!(
        decode(&[0x6F, 0xF0], &parms(3, 2, 2)),
        vec![0x6C, 0x60],
        "2-bit components are differenced per channel"
    );
    // 1-bit grey, eight samples: differenced 0,1,1,1,1,1,1,1 -> 0x7F.
    assert_eq!(
        decode(&[0x7F], &parms(1, 1, 8)),
        vec![0x55],
        "1-bit samples add modulo 2"
    );
}

#[test]
fn tiff_predictor_undoes_sixteen_bit_samples() {
    // Two 16-bit samples, big-endian: original 0x0100, 0x0102; differenced
    // 0x0100, 0x0002.
    assert_eq!(
        decode(&[0x01, 0x00, 0x00, 0x02], &parms(1, 16, 2)),
        vec![0x01, 0x00, 0x01, 0x02],
        "16-bit samples add as whole big-endian words"
    );
}

#[test]
fn tiff_predictor_streams_at_every_depth() {
    for (encoded, dict, expected) in [
        (vec![0x11, 0x11], parms(1, 4, 4), vec![0x12, 0x34]),
        (
            vec![0x01, 0x00, 0x00, 0x02],
            parms(1, 16, 2),
            vec![0x01, 0x00, 0x01, 0x02],
        ),
    ] {
        let specs = [FilterSpec {
            filter: Filter::FlateDecode,
            parms: Some(dict),
        }];
        let mut streamed = Vec::new();
        decode_rows_with_limit(&specs, &zlib(&encoded), 1 << 20, 0, |row| {
            streamed.extend_from_slice(row);
            Ok(())
        })
        .expect("streamed decode");
        assert_eq!(streamed, expected);
    }
}

#[test]
fn tiff_predictor_refuses_an_undefined_depth() {
    assert!(
        decode_filter(Filter::FlateDecode, &zlib(&[0]), Some(&parms(1, 3, 1))).is_err(),
        "3 bits per component is not a TIFF predictor depth"
    );
}
