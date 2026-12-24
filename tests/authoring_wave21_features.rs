use pdf2::{
    AnnotationAppearanceCharacteristics, AttachmentParameters, Document, FieldKind,
    MutableDocument, Object, PdfDate, Rect, SignatureFieldSpec,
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

fn plain() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn signature_field_creation_round_trips_and_refuses_bad_input() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.add_signature_field(
        0,
        Rect::new(10.0, 10.0, 150.0, 50.0),
        &SignatureFieldSpec {
            name: "Approval".into(),
            tooltip: Some("Sign here".into()),
            read_only: false,
            required: true,
        },
    )
    .expect("adds signature field");
    let document = reopened(edit);
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Approval");
    assert_eq!(fields[0].kind, FieldKind::Signature);
    assert_eq!(fields[0].flags, 2);
    let catalog = document
        .get_object(pdf2::ObjectId::new(1, 0))
        .expect("catalog");
    let acro = match catalog
        .as_dict()
        .and_then(|dict| dict.get(b"AcroForm"))
        .and_then(|value| match value {
            Object::Reference(id) => document.get_object(*id).ok(),
            other => Some(other.clone()),
        }) {
        Some(Object::Dictionary(dict)) => dict,
        other => panic!("acrform: {other:?}"),
    };
    assert_eq!(acro.get(b"SigFlags").and_then(Object::as_integer), Some(1));

    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    assert!(
        edit.add_signature_field(
            0,
            Rect::new(10.0, 10.0, 10.0, 50.0),
            &SignatureFieldSpec {
                name: "Bad".into(),
                ..SignatureFieldSpec::default()
            },
        )
        .is_err()
    );
    assert!(pdf2::fields(&reopened(edit)).expect("fields").is_empty());
}

fn annotations_pdf() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 80 40] >>",
    ])
}

#[test]
fn annotation_rotation_and_appearance_round_trip_and_refuse_bad_values() {
    let mut edit = MutableDocument::new(Document::open(annotations_pdf()).expect("opens"));
    edit.set_page_annotation_rotation(0, 0, Some(90))
        .expect("sets rotation");
    edit.set_page_annotation_appearance_characteristics(
        0,
        0,
        Some(&AnnotationAppearanceCharacteristics {
            rotation: Some(270),
            border_color: Some(vec![1.0, 0.0, 0.0]),
            background_color: Some(vec![0.5]),
            caption: Some("Note".into()),
        }),
    )
    .expect("sets appearance");
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_rotations(0).expect("rotations"),
        vec![Some(90)]
    );
    assert_eq!(
        document
            .page_annotation_appearance_characteristics(0)
            .expect("appearance"),
        vec![Some(AnnotationAppearanceCharacteristics {
            rotation: Some(270),
            border_color: Some(vec![1.0, 0.0, 0.0]),
            background_color: Some(vec![0.5]),
            caption: Some("Note".into()),
        })]
    );

    let mut edit = MutableDocument::new(Document::open(annotations_pdf()).expect("opens"));
    assert!(edit.set_page_annotation_rotation(0, 0, Some(45)).is_err());
    assert!(
        edit.set_page_annotation_appearance_characteristics(
            0,
            0,
            Some(&AnnotationAppearanceCharacteristics {
                rotation: None,
                border_color: Some(vec![1.5, 0.0, 0.0]),
                background_color: None,
                caption: None,
            }),
        )
        .is_err()
    );
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_rotations(0).expect("rotations"),
        vec![None]
    );

    let mut edit = MutableDocument::new(Document::open(annotations_pdf()).expect("opens"));
    edit.set_page_annotation_rotation(0, 0, Some(180))
        .expect("sets rotation");
    edit.set_page_annotation_rotation(0, 0, None)
        .expect("clears rotation");
    edit.set_page_annotation_appearance_characteristics(
        0,
        0,
        Some(&AnnotationAppearanceCharacteristics::default()),
    )
    .expect("sets empty appearance");
    edit.set_page_annotation_appearance_characteristics(0, 0, None)
        .expect("clears appearance");
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_rotations(0).expect("rotations"),
        vec![None]
    );
    assert_eq!(
        document
            .page_annotation_appearance_characteristics(0)
            .expect("appearance"),
        vec![None]
    );
}

#[test]
fn attachment_parameters_round_trip_and_validate() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("report.txt", b"hello", Some("desc"))
        .expect("attaches");
    let created = PdfDate::parse("D:20260102030405Z").expect("date");
    let modified = PdfDate::parse("D:20260203040506+01'00'").expect("date");
    let parameters = AttachmentParameters {
        subtype: Some("text/plain".into()),
        size: Some(5),
        creation_date: Some(created),
        modification_date: Some(modified),
        checksum: Some(b"abcd".to_vec()),
    };
    edit.set_attachment_parameters("report.txt", &parameters)
        .expect("sets parameters");
    let document = reopened(edit);
    assert_eq!(
        document.attachment_parameters("report.txt").expect("read"),
        Some(parameters)
    );
    assert_eq!(
        document.attachment_parameters("missing").expect("absent"),
        None
    );

    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    edit.attach_file("a.bin", b"x", None).expect("attaches");
    assert!(
        edit.set_attachment_parameters(
            "a.bin",
            &AttachmentParameters {
                size: Some(-1),
                ..AttachmentParameters::default()
            }
        )
        .is_err()
    );
    assert!(
        edit.set_attachment_parameters("missing", &AttachmentParameters::default())
            .is_err()
    );
    edit.set_attachment_parameters("a.bin", &AttachmentParameters::default())
        .expect("clears parameters");
    let document = reopened(edit);
    let cleared = document
        .attachment_parameters("a.bin")
        .expect("read")
        .expect("present");
    assert_eq!(cleared.subtype, None);
    assert_eq!(cleared.size, None);
    assert_eq!(cleared.creation_date, None);
    assert_eq!(cleared.checksum, None);
}

#[test]
fn annotation_quad_points_round_trip_and_refuse_bad_geometry() {
    let points = [(10.0, 40.0), (80.0, 40.0), (10.0, 10.0), (80.0, 10.0)];
    let mut edit = MutableDocument::new(Document::open(annotations_pdf()).expect("opens"));
    edit.set_page_annotation_quad_points(0, 0, Some(&points))
        .expect("sets quad points");
    let document = reopened(edit);
    assert_eq!(
        document.page_annotation_details(0).expect("details")[0].quad_points,
        points.to_vec()
    );

    let mut edit = MutableDocument::new(Document::open(annotations_pdf()).expect("opens"));
    assert!(
        edit.set_page_annotation_quad_points(0, 0, Some(&points[..3]))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_quad_points(0, 0, Some(&[]))
            .is_err()
    );
    assert!(
        edit.set_page_annotation_quad_points(
            0,
            0,
            Some(&[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (f64::NAN, 3.0)]),
        )
        .is_err()
    );
    let document = reopened(edit);
    assert!(
        document.page_annotation_details(0).expect("details")[0]
            .quad_points
            .is_empty()
    );

    let mut edit = MutableDocument::new(Document::open(annotations_pdf()).expect("opens"));
    edit.set_page_annotation_quad_points(0, 0, Some(&points))
        .expect("sets quad points");
    edit.set_page_annotation_quad_points(0, 0, None)
        .expect("clears quad points");
    let document = reopened(edit);
    assert!(
        document.page_annotation_details(0).expect("details")[0]
            .quad_points
            .is_empty()
    );
}
