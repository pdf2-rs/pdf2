//! Viewer print preference arrays are capped before resolution and scalar
//! preferences never descend into a direct array.

use pdf2::{Document, Error};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn with_viewer_preferences(preferences: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /ViewerPreferences {preferences} >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".into(),
    ]))
    .expect("opens")
}

#[test]
fn oversized_print_page_range_is_refused_before_resolving_entries() {
    // 4097 pairs of missing references: the pair ceiling must fire before any
    // entry is resolved.
    let entries = "99 0 R ".repeat(8194);
    let document = with_viewer_preferences(&format!("<< /PrintPageRange [{entries}] >>"));
    let error = document.viewer_print_preferences().expect_err("over cap");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "/PrintPageRange pairs",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn oversized_enforce_array_is_refused_before_resolving_entries() {
    let entries = "99 0 R ".repeat(4097);
    let document = with_viewer_preferences(&format!("<< /Enforce [{entries}] >>"));
    let error = document.viewer_print_preferences().expect_err("over cap");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "/Enforce entries",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}

#[test]
fn direct_array_viewer_preferences_is_refused_without_resolving_entries() {
    let document = with_viewer_preferences("[99 0 R 99 0 R]");
    let error = document
        .viewer_print_preferences()
        .expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "/ViewerPreferences must be a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn scalar_preference_does_not_resolve_a_direct_array() {
    let document = with_viewer_preferences("<< /Direction [99 0 R] >>");
    let error = document.viewer_preferences().expect_err("not a name");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "viewer preference must be name or string"
        ),
        "{error:?}"
    );
}
