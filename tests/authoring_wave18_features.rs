use pdf2::{Document, DocumentBuilder, MutableDocument, Rect};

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

fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    )
}

fn target_pdf() -> Vec<u8> {
    let content = stream("0 1 0 rg 0 0 100 100 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << >> >>",
        &content,
    ])
}

fn source_pdf() -> Vec<u8> {
    let first = stream("0 0 1 rg 10 10 40 40 re f\n");
    let second = stream("1 0 0 rg 0 0 50 50 re f\n");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 /MediaBox [0 0 300 200] /Resources << >> >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>",
        &first,
        "<< /Type /Annot /Subtype /Text /Rect [10 10 40 40] /Contents (note) /P 3 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Contents 7 0 R >>",
        &second,
    ])
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn import_page_copies_content_annotations_and_inherited_geometry() {
    let source = Document::open(source_pdf()).expect("source opens");
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target opens"));
    let id = edit.import_page(&source, 0).expect("imports page");
    assert_eq!(id.generation, 0);
    let document = reopened(edit);
    assert_eq!(document.page_count().expect("count"), 2);
    let page = document.page(1).expect("second page");
    let boxes = document.page_boxes(&page).expect("boxes");
    assert_eq!(boxes.media_box, Some(Rect::new(0.0, 0.0, 300.0, 200.0)));
    let content = document.page_content(&page).expect("content");
    assert!(String::from_utf8_lossy(&content).contains("0 0 1 rg"));
    let annotations = document.annotations_on(&page).expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0].subtype, "Text");
    assert_eq!(annotations[0].contents.as_deref(), Some("note"));
    // The original target page is untouched.
    let first = document
        .page_content(&document.page(0).expect("first"))
        .expect("content");
    assert!(String::from_utf8_lossy(&first).contains("0 1 0 rg"));
}

#[test]
fn import_page_refuses_out_of_range_and_leaves_pages_unchanged() {
    let source = Document::open(source_pdf()).expect("source opens");
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target opens"));
    assert!(edit.import_page(&source, 9).is_err());
    assert_eq!(edit.page_count().expect("count"), 1);
    let document = reopened(edit);
    assert_eq!(document.page_count().expect("count"), 1);
    // Importing the second source page picks its content and inherited box.
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("target opens"));
    edit.import_page(&source, 1).expect("imports second page");
    let document = reopened(edit);
    let page = document.page(1).expect("page");
    assert!(
        String::from_utf8_lossy(&document.page_content(&page).expect("content"))
            .contains("1 0 0 rg")
    );
}

#[test]
fn path_annotations_round_trip_with_geometry() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    edit.add_ink_annotation(
        0,
        &[
            vec![(10.0, 10.0), (30.0, 40.0), (50.0, 20.0)],
            vec![(60.0, 60.0), (80.0, 70.0)],
        ],
        [1.0, 0.0, 0.0],
        2.0,
    )
    .expect("ink");
    edit.add_polygon_annotation(
        0,
        &[(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)],
        Some([0.0, 0.0, 1.0]),
        Some([0.0, 1.0, 0.0]),
        1.5,
    )
    .expect("polygon");
    edit.add_polyline_annotation(
        0,
        &[(10.0, 90.0), (50.0, 70.0), (90.0, 90.0)],
        [0.0, 0.0, 0.0],
        1.0,
    )
    .expect("polyline");
    let document = reopened(edit);
    let subtypes: Vec<String> = document
        .annotations_on(&document.page(0).expect("page"))
        .expect("annotations")
        .into_iter()
        .map(|annotation| annotation.subtype)
        .collect();
    assert_eq!(subtypes, vec!["Ink", "Polygon", "Polyline"]);
    let geometry = document.annotation_geometry(0).expect("geometry");
    assert_eq!(geometry.len(), 3);
    assert_eq!(geometry[0].subtype, "Ink");
    assert_eq!(
        geometry[0].ink_paths,
        vec![
            vec![(10.0, 10.0), (30.0, 40.0), (50.0, 20.0)],
            vec![(60.0, 60.0), (80.0, 70.0)],
        ]
    );
    assert!(geometry[1].ink_paths.is_empty());
    assert_eq!(
        geometry[1].vertices,
        vec![(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)]
    );
    assert_eq!(
        geometry[2].vertices,
        vec![(10.0, 90.0), (50.0, 70.0), (90.0, 90.0)]
    );
}

#[test]
fn path_annotations_refuse_bad_geometry_without_mutating() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    assert!(
        edit.add_ink_annotation(0, &[], [1.0, 0.0, 0.0], 1.0)
            .is_err()
    );
    assert!(
        edit.add_ink_annotation(0, &[vec![(1.0, 1.0)]], [1.0, 0.0, 0.0], 1.0)
            .is_err()
    );
    assert!(
        edit.add_polygon_annotation(0, &[(1.0, 1.0), (2.0, 2.0)], Some([0.0; 3]), None, 1.0)
            .is_err()
    );
    assert!(
        edit.add_polygon_annotation(0, &[(1.0, 1.0), (2.0, 2.0), (3.0, 1.0)], None, None, 1.0)
            .is_err()
    );
    assert!(
        edit.add_polyline_annotation(0, &[(f64::NAN, 1.0), (2.0, 2.0)], [0.0; 3], 1.0)
            .is_err()
    );
    let document = reopened(edit);
    assert!(
        document
            .annotation_geometry(0)
            .expect("geometry")
            .is_empty()
    );
}

#[test]
fn catalog_version_round_trips_clears_and_refuses() {
    let mut edit = MutableDocument::new(Document::open(target_pdf()).expect("opens"));
    assert_eq!(edit.base().document_catalog_version().expect("read"), None);
    assert!(edit.set_catalog_version(Some("3.0")).is_err());
    assert!(edit.set_catalog_version(Some("2.1")).is_err());
    edit.set_catalog_version(Some("1.7")).expect("sets version");
    let document = reopened(edit);
    assert_eq!(
        document.document_catalog_version().expect("read"),
        Some("1.7".to_owned())
    );
    // The catalog /Version never changes the file header the reader sees.
    assert_eq!(document.version(), "2.0");

    let mut edit = MutableDocument::new(document);
    edit.clear_catalog_version().expect("clears");
    let document = reopened(edit);
    assert_eq!(document.document_catalog_version().expect("read"), None);

    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), b"");
    assert!(builder.set_catalog_version(Some("9.0")).is_err());
    builder
        .set_catalog_version(Some("2.0"))
        .expect("builder sets");
    let built = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(
        built.document_catalog_version().expect("read"),
        Some("2.0".to_owned())
    );
}
