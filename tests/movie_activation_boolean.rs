//! Boolean `/A` on a `/Movie` annotation is tolerated by the activation
//! reader: Table 189 makes `/A` either a boolean or an activation dictionary.

use pdf2::{Document, MovieTime};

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

fn read_annots(
    annots: &[&str],
    extra: Option<&str>,
) -> pdf2::Result<Vec<Option<pdf2::MovieActivation>>> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{}] >>",
            (0..annots.len())
                .map(|index| format!("{} 0 R", index + 4))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    objects.extend(annots.iter().map(|annot| (*annot).to_owned()));
    if let Some(extra) = extra {
        objects.push(extra.to_owned());
    }
    let pdf = build_pdf(&objects);
    Document::open(&pdf[..]).and_then(|doc| doc.page_annotation_movie_activations(0))
}

#[test]
fn boolean_a_reads_as_no_activation_dictionary() {
    let activations = read_annots(
        &[
            "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A true >>",
            "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A false >>",
            "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A 8 0 R >>",
            "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A << /Start 5 >> >>",
        ],
        Some("false"),
    )
    .expect("boolean /A is tolerated");
    assert_eq!(activations.len(), 4);
    assert_eq!(activations[0], None);
    assert_eq!(activations[1], None);
    assert_eq!(activations[2], None);
    assert_eq!(
        activations[3].as_ref().and_then(|a| a.start),
        Some(MovieTime::Value(5))
    );
}

#[test]
fn non_boolean_non_dictionary_a_is_still_refused() {
    for annot in [
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A 42 >>",
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A (true) >>",
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 10 10] /A << /Start -1 >> >>",
    ] {
        assert!(
            read_annots(&[annot], None).is_err(),
            "{annot} should be refused"
        );
    }
}
