//! Annotation rollover (`/AP /R`) and down (`/AP /D`) appearance extraction:
//! direct streams, state dictionaries, `/AS` selection parity, absence and
//! malformed role refusals.

use pdf2::{AppearanceRole, Document, Error, ObjectId, Rect};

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

fn roles_document() -> Document {
    Document::open(pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 11 0 R] >>"
            .to_vec(),
        // Direct role streams.
        b"<< /Type /Annot /Rect [0 0 10 10] \
          /AP << /N 12 0 R /R 13 0 R /D 14 0 R >> >>"
            .to_vec(),
        // `/AS /Off` selects from each role's state dictionary.
        b"<< /Type /Annot /Rect [0 0 10 10] /AS /Off \
          /AP << /N << /On 12 0 R /Off 13 0 R >> \
                   /R << /On 13 0 R /Off 14 0 R >> \
                   /D << /On 12 0 R /Off 13 0 R >> >> >>"
            .to_vec(),
        // `/AS /Off` misses `/D`, which only carries `/On`.
        b"<< /Type /Annot /Rect [0 0 10 10] /AS /Off \
          /AP << /N << /On 12 0 R /Off 13 0 R >> \
                   /R << /On 14 0 R /Off 12 0 R >> \
                   /D << /On 13 0 R >> >> >>"
            .to_vec(),
        // Malformed `/R` shape, absent `/D`.
        b"<< /Type /Annot /Rect [0 0 10 10] /AP << /N 12 0 R /R 42 >> >>".to_vec(),
        // Valid `/N` and `/R`, malformed `/D` state entry.
        b"<< /Type /Annot /Rect [0 0 10 10] /AS /On \
          /AP << /N << /On 12 0 R >> /R << /On 13 0 R >> \
                   /D << /On 42 >> >> >>"
            .to_vec(),
        // Only `/N` is present.
        b"<< /Type /Annot /Rect [0 0 10 10] /AS /On \
          /AP << /N << /On 12 0 R >> >> >>"
            .to_vec(),
        // Every role is `null`.
        b"<< /Type /Annot /Rect [0 0 10 10] \
          /AP << /N null /R null /D null >> >>"
            .to_vec(),
        // No `/AS`: each role selects its first state entry.
        b"<< /Type /Annot /Rect [0 0 10 10] \
          /AP << /N << /First 12 0 R /Second 13 0 R >> \
                   /R << /First 13 0 R /Second 14 0 R >> \
                   /D << /First 12 0 R >> >> >>"
            .to_vec(),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b"n"),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 20 20]", b"r"),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 30 30]", b"d"),
    ]))
    .expect("opens")
}

#[test]
fn direct_role_streams_decode_distinct_appearances() {
    let document = roles_document();
    let normal = document
        .page_annotation_appearance_role(0, 0, AppearanceRole::Normal)
        .expect("normal")
        .expect("direct /N");
    assert_eq!(
        normal,
        document
            .page_annotation_appearance(0, 0)
            .expect("normal delegates")
            .expect("direct /N")
    );
    for (role, stream_id, bbox, data) in [
        (
            AppearanceRole::Rollover,
            13,
            Rect::new(0.0, 0.0, 20.0, 20.0),
            b"r".as_slice(),
        ),
        (
            AppearanceRole::Down,
            14,
            Rect::new(0.0, 0.0, 30.0, 30.0),
            b"d".as_slice(),
        ),
    ] {
        let appearance = document
            .page_annotation_appearance_role(0, 0, role)
            .expect("role stream")
            .expect("direct stream");
        assert_eq!(appearance.state, None, "{role:?}");
        assert_eq!(appearance.stream, ObjectId::new(stream_id, 0), "{role:?}");
        assert_eq!(appearance.bbox, Some(bbox), "{role:?}");
        assert_eq!(appearance.data, data, "{role:?}");
    }
}

#[test]
fn role_state_dictionaries_select_and_report_missing_states_like_normal() {
    let document = roles_document();
    for (role, stream_id, data) in [
        (AppearanceRole::Normal, 13, b"r".as_slice()),
        (AppearanceRole::Rollover, 14, b"d"),
        (AppearanceRole::Down, 13, b"r"),
    ] {
        let appearance = document
            .page_annotation_appearance_role(0, 1, role)
            .expect("selected state")
            .expect("state stream");
        assert_eq!(appearance.state.as_deref(), Some("Off"), "{role:?}");
        assert_eq!(appearance.stream, ObjectId::new(stream_id, 0), "{role:?}");
        assert_eq!(appearance.data, data, "{role:?}");
    }

    for (role, stream_id) in [(AppearanceRole::Normal, 13), (AppearanceRole::Rollover, 12)] {
        assert_eq!(
            document
                .page_annotation_appearance_role(0, 2, role)
                .expect("selected state")
                .expect("state stream")
                .stream,
            ObjectId::new(stream_id, 0),
            "{role:?}"
        );
    }
    assert!(
        document
            .page_annotation_appearance_role(0, 2, AppearanceRole::Down)
            .expect("/D lacks Off")
            .is_none()
    );
}

#[test]
fn role_entries_refuse_malformed_shapes_and_absent_roles_return_none() {
    let document = roles_document();
    assert_eq!(
        document
            .page_annotation_appearance_role(0, 3, AppearanceRole::Normal)
            .expect("/N fine")
            .expect("/N stream")
            .stream,
        ObjectId::new(12, 0)
    );
    match document.page_annotation_appearance_role(0, 3, AppearanceRole::Rollover) {
        Err(Error::Malformed { what, .. }) => assert!(what.contains("/AP /R"), "{what}"),
        other => panic!("malformed /AP /R must be refused, got {other:?}"),
    }
    assert_eq!(
        document
            .page_annotation_appearance_role(0, 3, AppearanceRole::Down)
            .expect("/D absent"),
        None
    );
    for (role, stream_id) in [(AppearanceRole::Normal, 12), (AppearanceRole::Rollover, 13)] {
        assert_eq!(
            document
                .page_annotation_appearance_role(0, 4, role)
                .expect("valid role state")
                .expect("state stream")
                .stream,
            ObjectId::new(stream_id, 0)
        );
    }
    match document.page_annotation_appearance_role(0, 4, AppearanceRole::Down) {
        Err(Error::Malformed { what, .. }) => assert!(what.contains("/AP /D"), "{what}"),
        other => panic!("malformed /AP /D state entry must be refused, got {other:?}"),
    }

    assert!(
        document
            .page_annotation_appearance_role(0, 5, AppearanceRole::Normal)
            .expect("/N present")
            .is_some()
    );
    for role in [AppearanceRole::Rollover, AppearanceRole::Down] {
        assert_eq!(
            document
                .page_annotation_appearance_role(0, 5, role)
                .expect("missing role"),
            None
        );
    }
    for role in [
        AppearanceRole::Normal,
        AppearanceRole::Rollover,
        AppearanceRole::Down,
    ] {
        assert_eq!(
            document
                .page_annotation_appearance_role(0, 6, role)
                .expect("null role"),
            None
        );
        let first = document
            .page_annotation_appearance_role(0, 7, role)
            .expect("first state fallback")
            .expect("first state selected");
        assert_eq!(first.state.as_deref(), Some("First"), "{role:?}");
        let (stream_id, data) = match role {
            AppearanceRole::Normal => (12, b"n".as_slice()),
            AppearanceRole::Rollover => (13, b"r".as_slice()),
            AppearanceRole::Down => (12, b"n".as_slice()),
        };
        assert_eq!(first.stream, ObjectId::new(stream_id, 0), "{role:?}");
        assert_eq!(first.data, data, "{role:?}");
    }
}
