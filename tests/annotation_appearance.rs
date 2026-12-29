//! Annotation normal appearance extraction: fixture state selection, direct
//! streams, decoded bytes, `/BBox`/`/Matrix`, absence and malformed refusals.

use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf2::{AnnotationAppearance, Document, Error, ObjectId, Rect};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("read fixture")
}

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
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

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< /Length {} {dict} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[test]
fn missing_state_fixture_selects_on_off_and_reports_no_match() {
    let document = Document::open(fixture("annotation-missing-state.pdf")).expect("opens");
    assert_eq!(
        document
            .page_annotation_appearance(0, 0)
            .expect("missing state"),
        None,
        "/AS /Missing selects no stream"
    );

    let on = document
        .page_annotation_appearance(0, 1)
        .expect("/AS /On")
        .expect("selected /On");
    assert_eq!(
        on,
        AnnotationAppearance {
            state: Some("On".into()),
            stream: ObjectId::new(5, 0),
            bbox: Some(Rect::new(0.0, 0.0, 40.0, 40.0)),
            matrix: IDENTITY,
            data: b"0 1 0 rg 0 0 40 40 re f".to_vec(),
        }
    );

    let off = document
        .page_annotation_appearance(0, 2)
        .expect("/AS /Off")
        .expect("selected /Off");
    assert_eq!(off.state.as_deref(), Some("Off"));
    assert_eq!(off.stream, ObjectId::new(6, 0));
    assert_eq!(off.bbox, Some(Rect::new(0.0, 0.0, 40.0, 40.0)));
    assert_eq!(off.matrix, IDENTITY);
    assert_eq!(off.data, b"1 0 0 rg 0 0 40 40 re f");

    assert!(matches!(
        document.page_annotation_appearance(0, 3),
        Err(Error::Malformed { .. })
    ));
    assert!(matches!(
        document.page_annotation_appearance(1, 0),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn defaults_fixture_reads_direct_stream_and_no_appearance_cases() {
    let document = Document::open(fixture("annotation-defaults.pdf")).expect("opens");
    let direct = document
        .page_annotation_appearance(0, 6)
        .expect("direct /AP /N")
        .expect("blue form stream");
    assert_eq!(direct.state, None);
    assert_eq!(direct.stream, ObjectId::new(18, 0));
    assert_eq!(direct.bbox, Some(Rect::new(0.0, 0.0, 50.0, 50.0)));
    assert_eq!(direct.matrix, IDENTITY);
    assert_eq!(direct.data, b"0 0 1 rg 0 0 50 50 re f");

    assert_eq!(
        document.page_annotation_appearance(0, 0).expect("no /AP"),
        None
    );

    // Page 5 carries `/AP << >>` (object 50), `/N null` (51 -> 52), a state
    // dictionary missed by `/AS /Off` (53) and an empty `/N << >>` (55).
    for annotation in 4..8 {
        assert_eq!(
            document
                .page_annotation_appearance(4, annotation)
                .expect("no usable normal appearance"),
            None,
            "annotation {annotation}"
        );
    }
}

#[test]
fn appearance_reads_matrix_indirect_bbox_and_decoded_filters() {
    let packed = compress_to_vec_zlib(b"q BT ET Q", 6);
    let off_packed = compress_to_vec_zlib(b"off", 6);
    let document = Document::open(pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
          /AP << /N 9 0 R >> >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
          /AP << /N << /On 10 0 R /Off 11 0 R >> >> >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /AS /Bogus \
          /AP << /N << /On 10 0 R >> >> >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /AS /Off \
          /AP << /N << /On 10 0 R /Off 11 0 R >> >> >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
          /AP << /N 14 0 R >> >>"
            .to_vec(),
        stream(
            "/Type /XObject /Subtype /Form /BBox [10 20 30 40] \
             /Matrix [2 0 0 2 5 6] /Filter /FlateDecode",
            &packed,
        ),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 1] /Matrix [1 0 0]",
            b"on",
        ),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 20 10] /Filter /FlateDecode",
            &off_packed,
        ),
        b"[0 0 7 7]".to_vec(),
        b"[1 0 0 1 3 4]".to_vec(),
        stream(
            "/Type /XObject /Subtype /Form /BBox 12 0 R /Matrix 13 0 R",
            b"indirect",
        ),
    ]))
    .expect("opens");

    let first = document
        .page_annotation_appearance(0, 0)
        .expect("matrix and filter")
        .expect("form stream");
    assert_eq!(first.state, None);
    assert_eq!(first.stream, ObjectId::new(9, 0));
    assert_eq!(first.bbox, Some(Rect::new(10.0, 20.0, 30.0, 40.0)));
    assert_eq!(first.matrix, [2.0, 0.0, 0.0, 2.0, 5.0, 6.0]);
    assert_eq!(first.data, b"q BT ET Q", "the Flate filter is decoded");

    let fallback = document
        .page_annotation_appearance(0, 1)
        .expect("first state fallback")
        .expect("first entry selected without /AS");
    assert_eq!(fallback.state.as_deref(), Some("On"));
    assert_eq!(fallback.stream, ObjectId::new(10, 0));
    assert_eq!(fallback.bbox, None, "a three-number /BBox is malformed");
    assert_eq!(fallback.matrix, IDENTITY, "a short /Matrix is malformed");
    assert_eq!(fallback.data, b"on");

    assert_eq!(
        document.page_annotation_appearance(0, 2).expect("/AS miss"),
        None
    );

    let off = document
        .page_annotation_appearance(0, 3)
        .expect("/AS /Off")
        .expect("selected /Off");
    assert_eq!(off.state.as_deref(), Some("Off"));
    assert_eq!(off.stream, ObjectId::new(11, 0));
    assert_eq!(off.bbox, Some(Rect::new(0.0, 0.0, 20.0, 10.0)));
    assert_eq!(off.matrix, IDENTITY);
    assert_eq!(off.data, b"off");

    let indirect = document
        .page_annotation_appearance(0, 4)
        .expect("indirect /BBox and /Matrix")
        .expect("indirect-form stream");
    assert_eq!(indirect.stream, ObjectId::new(14, 0));
    assert_eq!(indirect.bbox, Some(Rect::new(0.0, 0.0, 7.0, 7.0)));
    assert_eq!(indirect.matrix, [1.0, 0.0, 0.0, 1.0, 3.0, 4.0]);
    assert_eq!(indirect.data, b"indirect");
}

#[test]
fn malformed_matrix_and_bbox_shapes_fall_back() {
    // A PDF real literal whose decimal magnitude overflows `f64` parses to
    // infinity, reaching the appearance dictionary as a non-finite number.
    let inf = format!("{}.0", "9".repeat(400));
    let valid_matrix = [2.0, 0.0, 0.0, 2.0, 1.0, 1.0];
    let valid_bbox = Some(Rect::new(0.0, 0.0, 5.0, 5.0));
    let cases = [
        (
            "five-entry /Matrix",
            "/BBox [0 0 5 5] /Matrix [1 0 0 1 5]".to_string(),
            IDENTITY,
            valid_bbox,
        ),
        (
            "seven-entry /Matrix",
            "/BBox [0 0 5 5] /Matrix [1 0 0 1 5 6 7]".to_string(),
            IDENTITY,
            valid_bbox,
        ),
        (
            "string /Matrix entry",
            "/BBox [0 0 5 5] /Matrix [1 0 0 1 (x) 0]".to_string(),
            IDENTITY,
            valid_bbox,
        ),
        (
            "infinite /Matrix entry",
            format!("/BBox [0 0 5 5] /Matrix [1 0 0 1 {inf} 0]"),
            IDENTITY,
            valid_bbox,
        ),
        (
            "five-entry /BBox",
            "/BBox [0 0 5 5 9] /Matrix [2 0 0 2 1 1]".to_string(),
            valid_matrix,
            None,
        ),
        (
            "infinite /BBox entry",
            format!("/BBox [0 0 5 {inf}] /Matrix [2 0 0 2 1 1]"),
            valid_matrix,
            None,
        ),
    ];
    let first_stream = 4 + cases.len();
    let annotations = (0..cases.len())
        .map(|index| {
            format!(
                "<< /Type /Annot /Rect [0 0 10 10] /AP << /N {} 0 R >> >>",
                first_stream + index
            )
        })
        .collect::<Vec<_>>();
    let annotation_refs = (0..cases.len())
        .map(|index| format!("{} 0 R", index + 4))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [{annotation_refs}] >>"
        )
        .into_bytes(),
    ];
    objects.extend(annotations.into_iter().map(String::into_bytes));
    objects.extend(
        cases.iter().map(|(_, extra, _, _)| {
            stream(&format!("/Type /XObject /Subtype /Form {extra}"), b"ok")
        }),
    );
    let document = Document::open(pdf(&objects)).expect("opens");

    for (index, (label, _, expected_matrix, expected_bbox)) in cases.iter().enumerate() {
        let appearance = document
            .page_annotation_appearance(0, index)
            .unwrap_or_else(|error| panic!("{label}: {error}"))
            .unwrap_or_else(|| panic!("{label}: no appearance"));
        assert_eq!(appearance.matrix, *expected_matrix, "{label} /Matrix");
        assert_eq!(appearance.bbox, *expected_bbox, "{label} /BBox");
    }
}

#[test]
fn malformed_ap_shapes_and_entries_are_refused() {
    let document = Document::open(pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 11 0 R] >>"
            .to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP 42 >>".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N 42 >> >>".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N << /On 42 >> >> >>".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP null >>".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N null >> >>".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N << /On null >> >> >>".to_vec(),
        b"42".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N 12 0 R >> >>".to_vec(),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 5 5]", b"ok"),
    ]))
    .expect("opens");

    for annotation in 0..3 {
        assert!(
            matches!(
                document.page_annotation_appearance(0, annotation),
                Err(Error::Malformed { .. })
            ),
            "annotation {annotation} must be refused"
        );
    }
    assert_eq!(
        document.page_annotation_appearance(0, 3).expect("null /AP"),
        None
    );
    assert_eq!(
        document.page_annotation_appearance(0, 4).expect("null /N"),
        None
    );
    assert_eq!(
        document
            .page_annotation_appearance(0, 5)
            .expect("null state entry"),
        None
    );
    assert!(
        matches!(
            document.page_annotation_appearance(0, 6),
            Err(Error::Malformed { .. })
        ),
        "a non-dictionary /Annots entry is refused"
    );
    assert_eq!(
        document
            .page_annotation_appearance(0, 7)
            .expect("missing /N target")
            .expect("stream object"),
        AnnotationAppearance {
            state: None,
            stream: ObjectId::new(12, 0),
            bbox: Some(Rect::new(0.0, 0.0, 5.0, 5.0)),
            matrix: IDENTITY,
            data: b"ok".to_vec(),
        }
    );
}

#[test]
fn appearance_chains_refuse_cycles_and_over_deep_references() {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N 6 0 R >> >>".to_vec(),
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N 8 0 R >> >>".to_vec(),
        b"7 0 R".to_vec(),
        b"6 0 R".to_vec(),
    ];
    for number in 8..24 {
        objects.push(format!("{} 0 R", number + 1).into_bytes());
    }
    objects.push(stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 5 5]",
        b"ok",
    ));
    let document = Document::open(pdf(&objects)).expect("opens");

    match document.page_annotation_appearance(0, 0) {
        Err(Error::Malformed { what, .. }) => {
            assert_eq!(what, "a cyclic indirect reference");
        }
        other => panic!("expected cyclic refusal, got {other:?}"),
    }
    match document.page_annotation_appearance(0, 1) {
        Err(Error::Malformed { what, .. }) => {
            assert_eq!(what, "an indirect reference chain deeper than 16");
        }
        other => panic!("expected depth refusal, got {other:?}"),
    }
}
