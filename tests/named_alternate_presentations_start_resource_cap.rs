//! Bounds on a slideshow's `/StartResource` string
//! (§7.7.4 Table 35, §13.5).

use pdf2::{Document, Error};

fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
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

fn document_with_start_resource(start_resource: &str) -> Document {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /AlternatePresentations << /Names [(show) 4 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        format!(
            "<< /Type /SlideShow /Subtype /Embedded /Resources << /Names [(root.svg) 5 0 R] >> /StartResource ({start_resource}) >>"
        ),
        "<< /Type /Filespec /F (root.svg) >>".to_owned(),
    ]);
    Document::open(&pdf[..]).expect("opens")
}

#[test]
fn rejects_start_resource_above_text_cap() {
    let long = "x".repeat(4097);
    let document = document_with_start_resource(&long);
    assert_eq!(
        document.named_alternate_presentations(),
        Err(Error::TooMany {
            what: "a text string",
            limit: 4096,
        })
    );
}

#[test]
fn accepts_in_cap_start_resource_in_resources() {
    let document = document_with_start_resource("root.svg");
    let named = document
        .named_alternate_presentations()
        .expect("named alternate presentations");
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].name, "show");
}
