//! Page `/PieceInfo` authoring round trips through the incremental overlay.

use pdf2::{Dictionary, Document, Error, MutableDocument, Object, PdfDate};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn page_with(piece_info: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Rotate 90 \
             /PieceInfo {piece_info} >>"
        ),
    ])
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

#[test]
fn page_piece_authoring_round_trips_and_clears() {
    let base = page_with("<< /OtherApp << /LastModified (D:20260101000000Z) /Private (keep) >> >>");
    let date = PdfDate::parse("D:20261216120000Z").expect("date");
    let mut private = Dictionary::new();
    private.insert("X", Object::Integer(1));
    let mut edit = MutableDocument::new(open(&base));
    edit.set_page_piece(0, "MyApp", Some(&date), Some(Object::Dictionary(private)))
        .expect("set piece");
    let saved = edit.save_incremental().expect("save incremental");
    assert!(saved.starts_with(&base));

    let reopened = open(&saved);
    let pieces = reopened.page_piece_info(0).expect("piece info");
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].application, "MyApp");
    assert_eq!(pieces[0].last_modified, Some(date));
    assert_eq!(pieces[0].private_type.as_deref(), Some("dictionary"));
    assert_eq!(pieces[1].application, "OtherApp");
    assert_eq!(pieces[1].private_type.as_deref(), Some("string"));
    assert_eq!(reopened.page(0).expect("page").rotate, 90);

    let mut edit = MutableDocument::new(open(&saved));
    edit.set_page_piece(0, "MyApp", None, None)
        .expect("clear fields");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    let pieces = reopened.page_piece_info(0).expect("piece info");
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].application, "MyApp");
    assert_eq!(pieces[0].last_modified, None);
    assert_eq!(pieces[0].private_type, None);
    assert_eq!(pieces[1].application, "OtherApp");

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_piece(0, "OtherApp")
        .expect("clear one application");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    let pieces = reopened.page_piece_info(0).expect("piece info");
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].application, "MyApp");

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_piece(0, "Missing")
        .expect("clearing an absent application is a no-op");
    assert!(edit.changes().is_empty());

    let mut edit = MutableDocument::new(open(&saved));
    edit.clear_page_piece_info(0).expect("clear piece info");
    let saved = edit.save_incremental().expect("save incremental");
    let reopened = open(&saved);
    assert!(reopened.page_piece_info(0).expect("piece info").is_empty());
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
}

#[test]
fn page_piece_authoring_refuses_invalid_values_atomically() {
    let base = page_with("<< >>");
    let date = PdfDate::parse("D:20261216120000Z").expect("date");
    let mut edit = MutableDocument::new(open(&base));
    assert!(matches!(
        edit.set_page_piece(0, "", Some(&date), None),
        Err(Error::Malformed { .. })
    ));
    let long_name = "a".repeat(4097);
    assert!(matches!(
        edit.set_page_piece(0, &long_name, Some(&date), None),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    let invalid_date = PdfDate {
        year: 2026,
        month: 13,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        offset_minutes: None,
    };
    assert!(matches!(
        edit.set_page_piece(0, "MyApp", Some(&invalid_date), None),
        Err(Error::Malformed { .. })
    ));
    assert!(edit.set_page_piece(1, "MyApp", Some(&date), None).is_err());
    assert!(edit.changes().is_empty());

    let broken = page_with("(not a dictionary)");
    let mut edit = MutableDocument::new(open(&broken));
    assert!(matches!(
        edit.set_page_piece(0, "MyApp", Some(&date), None),
        Err(Error::Malformed { .. })
    ));
    assert!(edit.changes().is_empty());

    let bad_entry = page_with("<< /Bad (not a dictionary) >>");
    let mut edit = MutableDocument::new(open(&bad_entry));
    assert!(matches!(
        edit.set_page_piece(0, "Bad", Some(&date), None),
        Err(Error::Malformed { .. })
    ));
    assert!(edit.changes().is_empty());

    let mut entries = String::from("<< ");
    for index in 0..4097 {
        entries.push_str(&format!("/App{index} << >> "));
    }
    entries.push_str(">>");
    let full = page_with(&entries);
    let mut edit = MutableDocument::new(open(&full));
    assert!(matches!(
        edit.set_page_piece(0, "New", Some(&date), None),
        Err(Error::TooMany { limit: 4096, .. })
    ));
    assert!(edit.changes().is_empty());
}
