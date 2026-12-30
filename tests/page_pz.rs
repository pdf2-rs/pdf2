//! Page preferred zoom `/PZ` (§7.7.3.3 Table 31, §14.10.6).

use pdf2::{Document, Error, MutableDocument, Object};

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

fn page(extra: &str) -> Document {
    Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Rotate 90 {extra} >>"),
    ]))
    .expect("opens")
}

fn malformed(document: &Document) {
    let error = document.page_preferred_zoom(0).expect_err("malformed /PZ");
    assert!(matches!(error, Error::Malformed { .. }), "{error:?}");
}

#[test]
fn preferred_zoom_reads_real_and_integer_values() {
    assert_eq!(
        page("/PZ 2.5").page_preferred_zoom(0).expect("reads"),
        Some(2.5)
    );
    assert_eq!(
        page("/PZ 3").page_preferred_zoom(0).expect("reads"),
        Some(3.0)
    );
    let indirect = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /PZ 4 0 R >>",
        "1.5",
    ]))
    .expect("opens");
    assert_eq!(
        indirect.page_preferred_zoom(0).expect("indirect reads"),
        Some(1.5)
    );
}

#[test]
fn preferred_zoom_absent_or_null_is_none() {
    assert_eq!(page("").page_preferred_zoom(0).expect("reads"), None);
    assert_eq!(
        page("/PZ null").page_preferred_zoom(0).expect("reads"),
        None
    );
}

#[test]
fn preferred_zoom_refuses_malformed_or_non_positive_values() {
    malformed(&page("/PZ /Big"));
    malformed(&page("/PZ (2)"));
    malformed(&page("/PZ [2]"));
    malformed(&page("/PZ << /V 2 >>"));
    malformed(&page("/PZ true"));
    malformed(&page("/PZ 0"));
    malformed(&page("/PZ -2.5"));
}

#[test]
fn preferred_zoom_set_and_clear_round_trip_preserving_page_keys() {
    let document = page("/Dur 4 /UserUnit 2");
    let before = document.page(0).expect("page");
    let mut edit = MutableDocument::new(document);
    edit.set_page_preferred_zoom(0, Some(1.75))
        .expect("sets zoom");
    let saved = edit.save_incremental().expect("saves");
    let updated = Document::open(&saved[..]).expect("reopens");
    assert_eq!(updated.page_preferred_zoom(0).expect("reads"), Some(1.75));
    let after = updated.page(0).expect("page");
    assert_eq!(after.rotate, before.rotate);
    assert_eq!(after.media_box, before.media_box);
    let dict = updated
        .get_object(after.id.expect("indirect page"))
        .expect("page dict");
    let dict = dict.as_dict().expect("dictionary");
    assert_eq!(dict.get(b"Dur"), Some(&Object::Integer(4)));
    assert_eq!(dict.get(b"UserUnit"), Some(&Object::Integer(2)));
    assert_eq!(dict.get(b"Rotate"), Some(&Object::Integer(90)));

    let mut edit = MutableDocument::new(updated);
    edit.set_page_preferred_zoom(0, None).expect("clears zoom");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
    assert_eq!(cleared.page_preferred_zoom(0).expect("reads"), None);
    let cleared_page = cleared.page(0).expect("page");
    assert_eq!(cleared_page.rotate, before.rotate);
    assert_eq!(cleared_page.media_box, before.media_box);
    let dict = cleared
        .get_object(cleared_page.id.expect("indirect page"))
        .expect("page dict");
    let dict = dict.as_dict().expect("dictionary");
    assert_eq!(dict.get(b"Dur"), Some(&Object::Integer(4)));
    assert_eq!(dict.get(b"UserUnit"), Some(&Object::Integer(2)));
    assert_eq!(dict.get(b"PZ"), None);
}

#[test]
fn preferred_zoom_setter_refuses_invalid_values_and_index() {
    let mut edit = MutableDocument::new(page(""));
    assert!(edit.set_page_preferred_zoom(0, Some(0.0)).is_err());
    assert!(edit.set_page_preferred_zoom(0, Some(-1.0)).is_err());
    assert!(edit.set_page_preferred_zoom(0, Some(f64::NAN)).is_err());
    assert!(
        edit.set_page_preferred_zoom(0, Some(f64::INFINITY))
            .is_err()
    );
    assert!(edit.set_page_preferred_zoom(1, Some(2.0)).is_err());
    assert_eq!(
        Document::open(edit.save_incremental().expect("saves"))
            .expect("reopens")
            .page_preferred_zoom(0)
            .expect("reads"),
        None
    );
}
