//! Movie activation array entries resolve indirect references.

use pdf2::{Document, MovieActivation, MovieScale, MovieTime, MovieWindowPosition};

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

// Objects: 1 catalog, 2 pages, 3 page, 4 movie annotation with indirect
// array elements, 5 movie annotation with direct entries, 6/7 Start value and
// timescale, 8 Duration value, 9/10 scale numerator and denominator, 11/12
// position coordinates.
fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A << /Start [6 0 R 7 0 R] /Duration [8 0 R 7 0 R] /FWScale [9 0 R 10 0 R] /FWPosition [11 0 R 12 0 R] >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A << /Start [6 2] /Duration [4 2] /FWScale [2 3] /FWPosition [0.5 1] >> >>".to_owned(),
        "6".to_owned(),
        "2".to_owned(),
        "4".to_owned(),
        "2".to_owned(),
        "3".to_owned(),
        "0.5".to_owned(),
        "1".to_owned(),
    ])
}

#[test]
fn resolves_indirect_activation_array_elements() {
    let doc = Document::open(&fixture()[..]).expect("opens");
    let activations = doc
        .page_annotation_movie_activations(0)
        .expect("reads activations");
    assert_eq!(activations.len(), 2);
    let expected = MovieActivation {
        start: Some(MovieTime::Scaled {
            value: 6,
            timescale: 2,
        }),
        duration: Some(MovieTime::Scaled {
            value: 4,
            timescale: 2,
        }),
        fw_scale: Some(MovieScale {
            numerator: 2,
            denominator: 3,
        }),
        fw_position: Some(MovieWindowPosition {
            horizontal: 0.5,
            vertical: 1.0,
        }),
        ..MovieActivation::default()
    };
    assert_eq!(activations[0], Some(expected));
    assert_eq!(activations[1], activations[0]);
}
