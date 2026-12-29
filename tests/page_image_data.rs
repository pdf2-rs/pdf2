//! Page image data extraction: resource images, inline images, terminal codecs
//! and bounded refusals.

use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf2::{Document, Error};

fn pdf_bytes(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn stream_bytes(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn open_page(content: &[u8], resources: &str, extra: &[Vec<u8>]) -> Document {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources {resources} >>"
        )
        .into_bytes(),
        stream_bytes("", content),
    ];
    objects.extend_from_slice(extra);
    Document::open(pdf_bytes(&objects)).expect("fixture opens")
}

#[test]
fn page_image_data_decodes_inline_and_preserves_terminal_codecs() {
    let jpeg = b"\xFF\xD8\xFF\xE0\x00\x10JPEG\xFF\xD9".to_vec();
    let compressed_jpeg = compress_to_vec_zlib(&jpeg, 6);
    let raw_pixels = vec![1u8, 2, 3, 4, 5, 6, 7, 8, 11, 12, 14, 15];
    let flate_pixels = compress_to_vec_zlib(&raw_pixels, 6);
    let mut content = b"q /Im1 Do Q\n".to_vec();
    content.extend_from_slice(b"BI /W 2 /H 2 /BPC 8 /CS /RGB ID ");
    content.extend_from_slice(&raw_pixels);
    content.extend_from_slice(b" EI\n");
    content.extend_from_slice(b"BI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID ");
    content.extend_from_slice(&flate_pixels);
    content.extend_from_slice(b" EI\n");
    let document = open_page(
        &content,
        "<< /XObject << /Im1 5 0 R /Im2 6 0 R /Im3 7 0 R >> >>",
        &[
            stream_bytes(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter [/FlateDecode /DCTDecode]",
                &compressed_jpeg,
            ),
            stream_bytes(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /JPXDecode",
                b"jpx-payload",
            ),
            stream_bytes(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceGray /Filter /JBIG2Decode",
                b"jbig2-payload",
            ),
        ],
    );
    let images = document.page_images(0).expect("page images");
    assert_eq!(images.len(), 5, "three resources then two inline images");
    assert_eq!(images[0].filters, ["FlateDecode", "DCTDecode"]);

    let dct = document.page_image_data(0, 0).expect("DCT image");
    assert_eq!(dct.codec.as_deref(), Some("DCTDecode"));
    assert!(dct.is_encoded());
    assert_eq!(
        dct.bytes, jpeg,
        "the Flate wrapper is unwound, JPEG stays encoded"
    );

    let jpx = document.page_image_data(0, 1).expect("JPX image");
    assert_eq!(jpx.codec.as_deref(), Some("JPXDecode"));
    assert_eq!(jpx.bytes, b"jpx-payload");

    let jbig2 = document.page_image_data(0, 2).expect("JBIG2 image");
    assert_eq!(jbig2.codec.as_deref(), Some("JBIG2Decode"));
    assert_eq!(jbig2.bytes, b"jbig2-payload");

    let inline = document.page_image_data(0, 3).expect("inline image");
    assert_eq!(inline.codec, None);
    assert!(!inline.is_encoded());
    assert_eq!(inline.bytes, raw_pixels);

    let inline_flate = document.page_image_data(0, 4).expect("inline Flate image");
    assert_eq!(inline_flate.codec, None);
    assert!(!inline_flate.is_encoded());
    assert_eq!(inline_flate.bytes, raw_pixels);
}

#[test]
fn page_image_data_refuses_bounds_caps_and_unstreamed_resources() {
    let raw_pixels = vec![1u8, 2, 3, 4, 5, 6, 7, 8, 11, 12, 14, 15];
    let content = b"BI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID \xFF\xFF\xFF EI\n".to_vec();
    let document = open_page(&content, "<< >>", &[]);
    assert_eq!(document.page_images(0).expect("images").len(), 1);
    assert!(matches!(
        document.page_image_data(0, 1),
        Err(Error::Malformed { .. })
    ));
    let message = document
        .page_image_data(0, 1)
        .expect_err("out-of-range image")
        .to_string();
    assert!(message.contains("image index"), "{message}");
    assert!(matches!(
        document.page_image_data(1, 0),
        Err(Error::Malformed { .. })
    ));

    let direct = open_page(
        b"",
        "<< /XObject << /Im1 << /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray >> >> >>",
        &[],
    );
    assert!(matches!(
        direct.page_image_data(0, 0),
        Err(Error::Malformed { .. })
    ));

    let compressed = compress_to_vec_zlib(&raw_pixels, 6);
    let capped = open_page(
        b"",
        "<< /XObject << /Im1 5 0 R >> >>",
        &[stream_bytes(
            "/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode",
            &compressed,
        )],
    );
    capped.set_decoded_limit(8);
    assert!(matches!(
        capped.page_image_data(0, 0),
        Err(Error::Limit { limit: 8, .. })
    ));

    let inline_flate = compress_to_vec_zlib(&vec![0u8; 16 * 16], 6);
    let mut content = b"BI /W 16 /H 16 /BPC 8 /CS /G /F /Fl ID ".to_vec();
    content.extend_from_slice(&inline_flate);
    content.extend_from_slice(b" EI\n");
    let inline_capped = open_page(&content, "<< >>", &[]);
    assert_eq!(inline_capped.page_images(0).expect("images").len(), 1);
    inline_capped.set_decoded_limit(128);
    assert!(matches!(
        inline_capped.page_image_data(0, 0),
        Err(Error::Limit { .. })
    ));
}

#[test]
fn page_images_refuses_more_than_4096_inline_images() {
    let mut content = Vec::new();
    for _ in 0..=4096 {
        content.extend_from_slice(b"BI /W 1 /H 1 /BPC 8 /CS /G ID A EI\n");
    }
    let document = open_page(&content, "<< >>", &[]);
    assert!(matches!(
        document.page_images(0),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}
