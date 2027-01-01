//! Single-pass named destination details: legacy `/Dests`, sorted `/Names`
//! trees, missing views and error ordering.

use pdf2::{
    DestinationKind, DestinationViewDetail, Document, Error, NamedDestinationDetail, ObjectId,
};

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

fn view(form: &str, args: &[Option<f64>]) -> DestinationViewDetail {
    DestinationViewDetail {
        form: form.to_owned(),
        args: args.to_vec(),
    }
}

#[test]
fn legacy_dests_details_are_sorted_and_match_single_lookup() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Zeta [3 0 R /XYZ null 20 1.5] /Alpha [3 0 R /FitH 100] \
/Fit [3 0 R /Fit] /MissingView [3 0 R] /Null null >>",
    ]))
    .expect("opens");
    let entries = document.named_destinations_detail().expect("details");
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["Alpha", "Fit", "MissingView", "Null", "Zeta"]);
    for entry in &entries {
        let detail = document
            .named_destination_detail(&entry.name)
            .expect("single lookup")
            .expect("present");
        assert_eq!(entry.destination, detail.destination, "{}", entry.name);
        assert_eq!(entry.view, detail.view, "{}", entry.name);
    }
    assert_eq!(entries[0].destination.page, Some(0));
    assert_eq!(entries[0].destination.page_ref, Some(ObjectId::new(3, 0)));
    assert_eq!(
        entries[0].destination.kind,
        DestinationKind::FitHorizontally
    );
    assert_eq!(entries[0].view, view("FitH", &[Some(100.0)]));
    assert_eq!(entries[1].view, view("Fit", &[]));
    assert_eq!(entries[2].view, view("Unknown", &[]));
    assert_eq!(entries[2].destination.page, Some(0));
    assert_eq!(entries[3].destination.page, None);
    assert_eq!(entries[3].destination.kind, DestinationKind::Unknown);
    assert_eq!(entries[3].view, view("Unknown", &[]));
    assert_eq!(entries[4].view, view("XYZ", &[None, Some(20.0), Some(1.5)]));
    let listed = document.named_destinations().expect("listed");
    assert_eq!(listed.len(), entries.len());
    for (listed, detailed) in listed.iter().zip(entries.iter()) {
        assert_eq!(listed.name, detailed.name);
        assert_eq!(listed.destination, detailed.destination);
    }
}

#[test]
fn name_tree_details_merge_with_legacy_dests_and_sort() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /middle [3 0 R /FitV 10] >> \
/Names << /Dests 4 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Names [(zeta) [3 0 R /FitBH null] (alpha) [3 0 R /FitR 1 2 3 4]] \
/Kids [5 0 R] >>",
        "<< /Names [(beta) [3 0 R /XYZ 1 null 2]] >>",
    ]))
    .expect("opens");
    let entries = document.named_destinations_detail().expect("details");
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["alpha", "beta", "middle", "zeta"]);
    let expected: [(&str, &str, &[Option<f64>]); 4] = [
        (
            "FitR",
            "alpha",
            &[Some(1.0), Some(2.0), Some(3.0), Some(4.0)],
        ),
        ("XYZ", "beta", &[Some(1.0), None, Some(2.0)]),
        ("FitV", "middle", &[Some(10.0)]),
        ("FitBH", "zeta", &[None]),
    ];
    for (entry, (form, name, args)) in entries.iter().zip(expected) {
        assert_eq!(entry.name, name);
        assert_eq!(entry.view, view(form, args), "{name}");
        assert_eq!(entry.destination.page, Some(0), "{name}");
        assert_eq!(entry.destination.page_ref, Some(ObjectId::new(3, 0)));
    }
    assert_eq!(entries[0].destination.kind, DestinationKind::FitRectangle);
    assert_eq!(entries[1].destination.kind, DestinationKind::Xyz);
    assert_eq!(entries[2].destination.kind, DestinationKind::FitVertically);
    assert_eq!(
        entries[3].destination.kind,
        DestinationKind::FitHorizontally
    );
}

#[test]
fn malformed_views_follow_name_order_after_listing_errors() {
    let views = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /zeta [3 0 R /XYZ 1 2] \
/alpha [3 0 R /Custom 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]))
    .expect("opens");
    let error = views
        .named_destinations_detail()
        .expect_err("malformed views are refused");
    assert!(
        matches!(error, Error::TooMany { limit: 16, .. }),
        "sorted name order reports alpha first: {error:?}"
    );

    let destination_error = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /badview [3 0 R /XYZ 1 2] \
/loop (loop) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]))
    .expect("opens");
    let error = destination_error
        .named_destinations_detail()
        .expect_err("cyclic destination is refused");
    match error {
        Error::Malformed { what, .. } => {
            assert_eq!(what, "a destination chain is nested too deeply");
        }
        other => panic!("expected a destination chain error, got {other:?}"),
    }

    let tree_error = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /badview [3 0 R /XYZ 1 2] >> \
/Names << /Dests << /Names [(good) [3 0 R /Fit] (noValue)] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]))
    .expect("opens");
    let error = tree_error
        .named_destinations_detail()
        .expect_err("malformed name tree is refused");
    match error {
        Error::Malformed { what, .. } => {
            assert_eq!(what, "a name tree entry has no value");
        }
        other => panic!("expected a name tree error, got {other:?}"),
    }
}

#[test]
fn empty_document_has_no_named_destination_details() {
    let document = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ]))
    .expect("opens");
    assert!(
        document
            .named_destinations_detail()
            .expect("details")
            .is_empty()
    );
    // Explicitly typed so the public parallel type is part of the assertion.
    let entries: Vec<NamedDestinationDetail> = Vec::new();
    assert_eq!(
        document.named_destinations_detail().expect("details"),
        entries
    );
}
