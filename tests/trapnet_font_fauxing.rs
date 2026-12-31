//! `/TrapNet` `/FontFauxing` references must resolve to `/Type /Font` dictionaries.

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ObjectId, Rect, TrapNetProperties,
};

fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn trapnet_pdf(font_ref: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        &format!(
            "<< /Type /Annot /Subtype /TrapNet /Rect [0 0 10 10] /FontFauxing [{font_ref}] >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "42",
    ])
}

fn assert_malformed(result: pdf2::Result<()>) {
    assert!(
        matches!(result, Err(Error::Malformed { .. })),
        "expected Malformed, got {result:?}"
    );
}

#[test]
fn trapnet_font_fauxing_read_requires_font_dictionaries() {
    let valid = Document::open(&trapnet_pdf("5 0 R")[..]).expect("opens");
    let nets = valid.trapnet_annotations(0).expect("valid font reads");
    assert_eq!(nets[0].font_fauxing, vec![ObjectId::new(5, 0)]);

    for reference in [
        "99 0 R", // dangling
        "6 0 R",  // dictionary with another /Type
        "7 0 R",  // integer object
    ] {
        let document = Document::open(&trapnet_pdf(reference)[..]).expect("opens");
        assert_malformed(document.trapnet_annotations(0).map(|_| ()));
    }
}

fn blank() -> Document {
    Document::open(
        &pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        ])[..],
    )
    .expect("opens")
}

fn properties(font: ObjectId) -> TrapNetProperties {
    TrapNetProperties {
        font_fauxing: vec![font],
        ..TrapNetProperties::default()
    }
}

#[test]
fn trapnet_font_fauxing_write_requires_font_dictionaries() {
    let mut edit = MutableDocument::new(blank());
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type1"));
    font.insert("BaseFont", Object::name("Helvetica"));
    let font = edit.add_object(Object::Dictionary(font));
    let non_font = edit.add_object(Object::Dictionary(Dictionary::new()));
    let integer = edit.add_object(Object::Integer(42));
    let missing = ObjectId::new(99, 0);
    let baseline = edit.changes().len();

    edit.add_trapnet_annotation(0, Rect::new(0.0, 0.0, 10.0, 10.0), &properties(font))
        .expect("valid font adds");
    let added = edit.changes().len();

    for id in [missing, non_font, integer] {
        assert_malformed(
            edit.add_trapnet_annotation(0, Rect::new(0.0, 0.0, 10.0, 10.0), &properties(id))
                .map(|_| ()),
        );
        assert_eq!(edit.changes().len(), added, "refusal left no changes");
    }
    assert!(added > baseline);
    let document = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    let nets = document.trapnet_annotations(0).expect("reads");
    assert_eq!(nets[0].font_fauxing, vec![font]);
}
