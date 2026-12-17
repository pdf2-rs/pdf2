use pdf2::{Document, Error};
use std::fmt::Write as _;

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(summary_bytes(objects.len(), &offsets, xref).as_slice());
    out
}

fn summary_bytes(count: usize, offsets: &[usize], xref: usize) -> Vec<u8> {
    let mut out = format!("xref\n0 {}\n0000000000 65535 f \n", count + 1).into_bytes();
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            count + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn blend_mode_arrays_are_capped_at_4096_entries() {
    let modes = "/Normal ".repeat(4097);
    let resources = format!("<< /ExtGState << /GS0 << /BM [{modes}] >> >> >>");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources {resources} >>"),
    ];
    let document = Document::open(pdf(&objects)).expect("opens");
    assert!(matches!(
        document.page_uses_transparency(0),
        Err(Error::TooMany {
            what: "/BM entries",
            limit: 4096
        })
    ));
}

#[test]
fn measurement_annotations_are_capped_at_4096_entries() {
    let entries = "0 ".repeat(4097);
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{entries}] >>");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        page,
    ];
    let document = Document::open(pdf(&objects)).expect("opens");
    assert!(matches!(
        document.measurements(0),
        Err(Error::TooMany {
            what: "page annotation entries",
            limit: 4096
        })
    ));
}

#[test]
fn extensions_dictionary_is_capped_at_4096_entries() {
    let mut extensions = String::from("<< ");
    for index in 0..4097 {
        let _ = write!(extensions, "/D{index} << /BaseVersion /1.7 >> ");
    }
    extensions.push_str(">>");
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R /Extensions {extensions} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_string(),
    ];
    let document = Document::open(pdf(&objects)).expect("opens");
    assert!(matches!(
        document.extensions(),
        Err(Error::TooMany {
            what: "/Extensions entries",
            limit: 4096
        })
    ));
}
