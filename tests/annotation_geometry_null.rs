//! A null `/InkList` or `/Vertices` annotation entry is absent (7.3.9).
//!
//! The annotation geometry reader rejected a top-level null as a non-array,
//! so an Ink annotation whose sketch or vertices were explicitly cleared with
//! `null` failed the whole `annotation_geometry` call instead of reporting an
//! empty list.

use pdf2::Document;

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

#[test]
fn a_null_ink_list_reads_as_no_strokes() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Ink /Rect [0 0 50 50] /InkList null /Vertices [1 2 3 4] >>",
    ]))
    .expect("opens");
    let geometry = document.annotation_geometry(0).expect("geometry");
    assert_eq!(geometry.len(), 1);
    assert!(geometry[0].ink_paths.is_empty());
    assert_eq!(geometry[0].vertices, vec![(1.0, 2.0), (3.0, 4.0)]);
}

#[test]
fn an_indirect_null_vertices_entry_reads_as_no_vertices() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Ink /Rect [0 0 50 50] /InkList [[0 0 10 10]] /Vertices 5 0 R >>",
        "null",
    ]))
    .expect("opens");
    let geometry = document.annotation_geometry(0).expect("geometry");
    assert_eq!(geometry.len(), 1);
    assert_eq!(geometry[0].ink_paths, vec![vec![(0.0, 0.0), (10.0, 10.0)]]);
    assert!(geometry[0].vertices.is_empty());
}
