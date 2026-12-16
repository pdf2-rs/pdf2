//! Editing an opened document: the overlay (M2), and the save once it lands.
//!
//! The base document is never modified, which is the property the whole model
//! rests on (ADR 0006): a reader that keeps the `Document` sees the file as it
//! was, and only the overlay knows about the edit.

use pdf2::{Document, Error, FieldValue, MutableDocument, Object, ObjectId};

const TEXT: &[u8] = include_bytes!("fixtures/text.pdf");

fn opened() -> Document {
    Document::open(TEXT).expect("text.pdf opens")
}

/// The catalog's id, from the trailer's `/Root`.
fn catalog_id(document: &Document) -> ObjectId {
    match document.trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        other => panic!("trailer /Root is {other:?}"),
    }
}

#[test]
fn remove_page_updates_the_page_tree_and_round_trips() {
    let mut edit = MutableDocument::new(opened());
    edit.add_page(b"").expect("first added page");
    edit.add_page(b"").expect("second added page");
    assert_eq!(edit.page_count().expect("count"), 3);
    edit.remove_page(0).expect("remove base page");
    edit.remove_page(1).expect("remove second added page");
    assert_eq!(edit.page_count().expect("count"), 1);
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(&saved[..]).expect("reopens");
    assert_eq!(document.page_count().expect("reopened count"), 1);
    let catalog = document.catalog().expect("catalog");
    let pages_id = catalog
        .as_dict()
        .and_then(|dict| dict.get(b"Pages"))
        .and_then(Object::as_reference)
        .expect("/Pages");
    let pages = document.get_object(pages_id).expect("pages");
    assert_eq!(
        pages.as_dict().and_then(|dict| dict.get(b"Count")),
        Some(&Object::Integer(1)),
        "the root /Count follows removals"
    );
    assert!(edit.remove_page(9).is_err(), "out-of-range removal refused");
}

#[test]
fn set_info_fields_writes_the_trailer_dictionary() {
    let mut edit = MutableDocument::new(opened());
    let info = pdf2::DocumentInfo {
        title: Some("Edited title".into()),
        author: Some("A. Author".into()),
        creation_date: Some("D:20261216120000Z".into()),
        ..Default::default()
    };
    edit.set_info_fields(&info).expect("set info");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.info_fields().expect("info"), Some(info));
    let invalid = pdf2::DocumentInfo {
        modification_date: Some("not a date".into()),
        ..Default::default()
    };
    assert!(
        MutableDocument::new(opened())
            .set_info_fields(&invalid)
            .is_err()
    );
}

#[test]
fn set_metadata_attaches_an_xmp_packet_that_reopens() {
    let xmp = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'><dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Edited title</rdf:li></rdf:Alt></dc:title><pdf:Producer>pdf2</pdf:Producer></rdf:Description></rdf:RDF></x:xmpmeta>";
    let mut edit = MutableDocument::new(opened());
    edit.set_metadata(xmp.as_bytes()).expect("set metadata");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert!(reopened.has_metadata().expect("has metadata"));
    let fields = reopened
        .metadata_fields()
        .expect("fields")
        .expect("present");
    assert_eq!(fields.title.as_deref(), Some("Edited title"));
    assert_eq!(fields.producer.as_deref(), Some("pdf2"));
    assert_eq!(
        reopened.metadata().expect("raw").expect("raw present"),
        xmp.as_bytes()
    );
}

#[test]
fn a_replaced_object_reads_back_new_from_the_overlay_and_old_from_the_base() {
    let base = opened();
    let id = catalog_id(&base);
    let original = base.get_object(id).expect("the catalog reads");
    let mut edit = MutableDocument::new(base);

    let mut replaced = pdf2::Dictionary::new();
    replaced.insert("Type", Object::Name(b"Catalog".to_vec()));
    replaced.insert("AnEdit", Object::Integer(42));
    edit.set_object(id, Object::Dictionary(replaced));

    assert_eq!(
        edit.get_object(id).expect("the overlay answers"),
        Object::Dictionary({
            let mut dict = pdf2::Dictionary::new();
            dict.insert("Type", Object::Name(b"Catalog".to_vec()));
            dict.insert("AnEdit", Object::Integer(42));
            dict
        }),
        "the overlay returns what was set"
    );
    assert_eq!(
        edit.base().get_object(id).expect("the base still answers"),
        original,
        "the base document is untouched"
    );
    assert_eq!(edit.changes().len(), 1, "one change is recorded");
}

#[test]
fn a_deleted_object_is_absent_from_the_overlay_and_still_there_in_the_base() {
    let base = opened();
    let id = catalog_id(&base);
    let original = base.get_object(id).expect("the catalog reads");
    let mut edit = MutableDocument::new(base);

    edit.delete_object(id);

    assert!(
        edit.get_object(id).is_err(),
        "a deleted object reads as absent"
    );
    assert!(
        edit.base().get_object(id).is_ok(),
        "the base still has it: the deletion is an overlay fact, not a byte edit"
    );
    assert_eq!(
        edit.deleted().iter().copied().collect::<Vec<_>>(),
        vec![id.number]
    );

    // Deleting what the overlay added leaves no trace at all: there is no `f` row
    // to write for an object the file never had.
    let added = edit.add_object(Object::Integer(7));
    edit.delete_object(added);
    assert!(!edit.changes().contains_key(&added));
    assert!(!edit.deleted().contains(&added.number));
    assert_eq!(edit.base().get_object(id).unwrap(), original);
}

#[test]
fn added_objects_take_numbers_from_size_and_never_reuse_them() {
    let base = opened();
    let size = match base.trailer().get(b"Size") {
        Some(Object::Integer(size)) => *size as u32,
        other => panic!("trailer /Size is {other:?}"),
    };
    let mut edit = MutableDocument::new(base);
    assert_eq!(edit.next_object(), size.max(edit.next_object()));

    let first = edit.add_object(Object::Integer(1));
    let second = edit.add_object(Object::Integer(2));
    assert_eq!(
        first.number, size,
        "the first added number is the base's /Size"
    );
    assert_eq!(second.number, size + 1, "numbers increase by one");
    assert_eq!(edit.get_object(first).unwrap(), Object::Integer(1));
    assert_eq!(edit.get_object(second).unwrap(), Object::Integer(2));
}

#[test]
fn set_page_boxes_write_rects_and_reopen_normalised() {
    use pdf2::Rect;
    let mut edit = MutableDocument::new(opened());
    edit.set_page_media_box(0, Rect::new(0.0, 0.0, 200.0, 300.0))
        .expect("media box");
    edit.set_page_crop_box(0, Rect::new(10.0, 20.0, 90.0, 120.0))
        .expect("crop box");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let page = reopened.page(0).expect("page");
    assert_eq!(page.media_box, Some(Rect::new(0.0, 0.0, 200.0, 300.0)));
    assert_eq!(page.crop_box, Some(Rect::new(10.0, 20.0, 90.0, 120.0)));
    assert!(
        edit.set_page_media_box(9, Rect::new(0.0, 0.0, 1.0, 1.0))
            .is_err()
    );
    let mut edit = MutableDocument::new(opened());
    edit.set_page_trim_box(0, Rect::new(5.0, 6.0, 195.0, 294.0))
        .expect("trim box");
    edit.set_page_bleed_box(0, Rect::new(1.0, 2.0, 199.0, 298.0))
        .expect("bleed box");
    edit.set_page_art_box(0, Rect::new(3.0, 4.0, 197.0, 296.0))
        .expect("art box");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let page = reopened.page(0).expect("page");
    let dict = reopened
        .get_object(page.id.expect("page id"))
        .expect("page object")
        .as_dict()
        .cloned()
        .expect("dictionary");
    let array = |key: &[u8]| match dict.get(key) {
        Some(Object::Array(items)) => items.clone(),
        other => panic!("{}: {other:?}", String::from_utf8_lossy(key)),
    };
    assert_eq!(array(b"TrimBox").len(), 4);
    assert_eq!(array(b"BleedBox").len(), 4);
    assert_eq!(array(b"ArtBox").len(), 4);
    assert!(
        edit.set_page_trim_box(9, Rect::new(0.0, 0.0, 1.0, 1.0))
            .is_err()
    );
}

#[test]
fn set_page_rotation_writes_rotate_and_reopens_normalised() {
    let mut edit = MutableDocument::new(opened());
    edit.set_page_rotation(0, 90).expect("rotate 90");
    edit.set_page_rotation(0, 450)
        .expect("450 normalises to 90");
    assert_eq!(edit.page(0).expect("page").rotate, 90);
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(reopened.page(0).expect("page").rotate, 90);
    assert!(edit.set_page_rotation(0, 45).is_err(), "45 refused");
    assert!(edit.set_page_rotation(9, 90).is_err(), "past the last page");
}

#[test]
fn an_added_page_appears_in_the_overlay_and_not_in_the_base() {
    let base = opened();
    let before = base.page_count().expect("text.pdf has pages");
    let base_first = base.page(0).expect("the first page reads");
    let mut edit = MutableDocument::new(base);

    let page = edit
        .add_page(b"BT /F1 24 Tf 72 720 Td (a page added by an edit) Tj ET")
        .expect("the page is added");

    assert_eq!(
        edit.page_count().expect("the overlay counts"),
        before + 1,
        "the page count grows in the overlay"
    );
    assert_eq!(
        edit.base().page_count().expect("the base counts"),
        before,
        "the base document still reports the old count"
    );
    let added = edit.page(before).expect("the added page is last");
    assert_eq!(
        added.id,
        Some(page),
        "the added page has the id handed back"
    );
    assert_eq!(
        added.media_box, base_first.media_box,
        "the new page inherits the document's box rather than the default"
    );
    assert_eq!(added.contents.len(), 1, "the page has its content stream");
}

#[test]
fn adding_past_the_page_ceiling_is_refused_before_anything_changes() {
    let base = opened();
    let pages = base.page_count().expect("text.pdf has pages");
    let mut edit = MutableDocument::new(base);
    edit.base().set_page_limit(pages);
    let next_before = edit.next_object();

    let error = edit
        .add_page(b"BT (over the ceiling) Tj ET")
        .expect_err("the ceiling fires");
    match error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "the page tree");
            assert_eq!(limit, pages);
        }
        other => panic!("expected Error::TooMany, got {other:?}"),
    }
    assert_eq!(edit.page_count().unwrap(), pages, "no page was added");
    assert!(edit.changes().is_empty(), "nothing was written");
    assert_eq!(edit.next_object(), next_before, "no number was consumed");
}

#[test]
fn a_saved_edit_starts_with_the_base_and_reopens_with_the_page() {
    let base = opened();
    let pages_before = base.page_count().expect("text.pdf has pages");
    let first_page_before = base
        .extract_text(&base.page(0).expect("the first page reads"))
        .expect("the first page's text extracts");
    let mut edit = MutableDocument::new(base);
    edit.add_page(b"BT /F1 18 Tf 72 720 Td (a page added by an edit) Tj ET")
        .expect("the page is added");

    let saved = edit.save_incremental().expect("the edit saves");

    assert!(
        saved.starts_with(TEXT),
        "the saved bytes start with the base bytes: {} appended",
        saved.len() - TEXT.len()
    );
    let reopened = Document::open(&saved[..]).expect("the saved file opens");
    assert_eq!(
        reopened.page_count().expect("the saved file counts"),
        pages_before + 1,
        "one page more than the base"
    );
    assert_eq!(
        reopened
            .extract_text(&reopened.page(0).expect("the first page reads"))
            .expect("the first page's text extracts"),
        first_page_before,
        "the first page still extracts what it did"
    );
    let added = reopened.page(pages_before).expect("the added page is last");
    assert_eq!(
        reopened
            .extract_text(&added)
            .expect("the added page's text extracts"),
        "a page added by an edit",
        "the added page's own text extracts"
    );
}

#[test]
fn a_deleted_object_is_a_free_row_and_the_saved_file_still_opens() {
    // A base with an object nothing references: deleting a live one would leave
    // the page pointing at a free entry, which is a broken document, not a test.
    // The builder gives a file whose spare object can go without touching the
    // page's text.
    let mut builder = Document::new();
    builder.add_page(
        pdf2::Rect::new(0.0, 0.0, 612.0, 792.0),
        "BT /F1 18 Tf 72 700 Td (a page worth keeping) Tj ET",
    );
    let spare = builder.add_object(Object::Integer(1234));
    let base_bytes = builder.save().expect("the base saves");
    let base = Document::open(&base_bytes[..]).expect("the base opens");
    assert!(base.contains_object(spare), "the spare object is live");
    let text_before = base
        .extract_text(&base.page(0).expect("the page reads"))
        .expect("the page's text extracts");

    let mut edit = MutableDocument::new(base);
    edit.delete_object(ObjectId::new(spare, 0));
    assert!(
        edit.get_object(ObjectId::new(spare, 0)).is_err(),
        "deleted in the overlay"
    );

    let saved = edit.save_incremental().expect("the edit saves");
    assert!(
        saved.starts_with(&base_bytes[..]),
        "the saved bytes start with the base bytes"
    );
    let section = String::from_utf8_lossy(&saved[base_bytes.len()..]).to_string();
    assert!(
        section.contains("0000000000 00001 f"),
        "the deletion is a free row in the appended section:\n{section}"
    );

    let reopened = Document::open(&saved[..]).expect("the saved file opens");
    assert!(
        !reopened.contains_object(spare),
        "the deleted number is free in the saved file"
    );
    assert_eq!(
        reopened
            .extract_text(&reopened.page(0).expect("the page reads"))
            .expect("the page's text still extracts"),
        text_before,
        "the page is untouched by the deletion"
    );
}

#[test]
fn a_saved_edit_can_be_opened_edited_and_saved_again() {
    // A second update over the first: the appended section has to be readable as
    // a base, with its own `/Prev` chain, or editing is a one-shot operation.
    let first = {
        let mut edit = MutableDocument::new(opened());
        edit.add_page(b"BT /F1 18 Tf 72 700 Td (first edit) Tj ET")
            .expect("the first page is added");
        edit.save_incremental().expect("the first edit saves")
    };
    let second = {
        let base = Document::open(&first[..]).expect("the first save opens");
        let mut edit = MutableDocument::new(base);
        edit.add_page(b"BT /F1 18 Tf 72 600 Td (second edit) Tj ET")
            .expect("the second page is added");
        edit.save_incremental().expect("the second edit saves")
    };

    assert!(
        second.starts_with(&first[..]),
        "each save appends to what it opened"
    );
    let reopened = Document::open(&second[..]).expect("the second save opens");
    assert_eq!(
        reopened.page_count().expect("the second save counts"),
        3,
        "one page from the base and one from each edit"
    );
    let texts: Vec<String> = (0..3)
        .map(|index| {
            reopened
                .extract_text(&reopened.page(index).expect("the page reads"))
                .expect("the page's text extracts")
        })
        .collect();
    assert!(
        texts[1].contains("first edit"),
        "the first edit is intact: {texts:?}"
    );
    assert!(
        texts[2].contains("second edit"),
        "the second edit is there: {texts:?}"
    );
}

/// The offset the newest `startxref` names, read from the raw bytes.
fn last_startxref(bytes: &[u8]) -> i64 {
    let at = bytes
        .windows(b"startxref".len())
        .rposition(|window| window == b"startxref")
        .expect("a startxref");
    let rest = &bytes[at + b"startxref".len()..];
    let start = rest
        .iter()
        .position(|byte| byte.is_ascii_digit())
        .expect("a startxref offset");
    let end = start
        + rest[start..]
            .iter()
            .position(|byte| !byte.is_ascii_digit())
            .expect("the end of the offset");
    core::str::from_utf8(&rest[start..end])
        .expect("ASCII digits")
        .parse()
        .expect("a number")
}

#[test]
fn the_appended_trailer_names_the_previous_section_and_keeps_the_first_identifier() {
    const TWIN: &[u8] = include_bytes!("fixtures/plain-twin.pdf");
    let base = Document::open(TWIN).expect("plain-twin.pdf opens");
    let base_ids = match base.trailer().get(b"ID") {
        Some(Object::Array(ids)) => ids.clone(),
        other => panic!("the base /ID is {other:?}"),
    };
    assert_eq!(base_ids.len(), 2, "the base has two identifier strings");
    let mut edit = MutableDocument::new(base);
    edit.add_page(b"BT /F1 18 Tf 72 700 Td (added) Tj ET")
        .expect("the page is added");
    let expected_size = edit.next_object();

    let saved = edit.save_incremental().expect("the edit saves");

    // `/Prev` is the base's last `startxref`, read from the bytes rather than
    // remembered: that is the number a reader follows into the previous section.
    let appended = &saved[TWIN.len()..];
    let section = String::from_utf8_lossy(appended).to_string();
    assert!(
        section.contains(&format!("/Prev {}", last_startxref(TWIN))),
        "the trailer names the base's last section:\n{section}"
    );

    let reopened = Document::open(&saved[..]).expect("the saved file opens");
    let trailer = reopened.trailer();
    assert_eq!(
        trailer.get(b"Prev"),
        Some(&Object::Integer(last_startxref(TWIN))),
        "the newest trailer's /Prev is the base's startxref"
    );
    assert_eq!(
        trailer.get(b"Size"),
        Some(&Object::Integer(i64::from(expected_size))),
        "the newest trailer's /Size covers the highest number written"
    );

    // `14.4`: the first string is permanent — an encrypted file's key derives
    // from it — and the second is the one an update replaces.
    let ids = match trailer.get(b"ID") {
        Some(Object::Array(ids)) => ids.clone(),
        other => panic!("the saved /ID is {other:?}"),
    };
    assert_eq!(ids.len(), 2, "still two identifier strings");
    assert_eq!(ids[0], base_ids[0], "the first string is byte-identical");
    assert_ne!(ids[1], base_ids[1], "the second string changed");
}

#[test]
fn a_base_without_an_identifier_gets_no_identifier_from_the_update() {
    let base = opened();
    assert!(
        base.trailer().get(b"ID").is_none(),
        "text.pdf carries no /ID"
    );
    let mut edit = MutableDocument::new(base);
    edit.add_page(b"BT /F1 18 Tf 72 700 Td (added) Tj ET")
        .expect("the page is added");
    let saved = edit.save_incremental().expect("the edit saves");

    let section = String::from_utf8_lossy(&saved[TEXT.len()..]).to_string();
    assert!(
        !section.contains("/ID"),
        "an update invents no identifier:\n{section}"
    );
    let reopened = Document::open(&saved[..]).expect("the saved file opens");
    assert!(
        reopened.trailer().get(b"ID").is_none(),
        "the saved file has no /ID either"
    );
}

#[test]
fn a_save_past_the_object_ceiling_returns_too_many_and_produces_no_bytes() {
    let base = opened();
    let pages = base.page_count().expect("text.pdf has pages");
    let mut edit = MutableDocument::new(base);
    // Three pages is six objects: a page and its content stream each, plus the
    // rewritten page tree. A ceiling of two is below that and above nothing.
    edit.base().set_object_limit(2);
    for index in 0..3 {
        edit.add_page(format!("BT /F1 18 Tf 72 700 Td (page {index}) Tj ET"))
            .expect("the page is added in memory");
    }
    assert!(
        edit.changes().len() > 2,
        "the overlay holds more than the ceiling: {}",
        edit.changes().len()
    );

    let error = edit
        .save_incremental()
        .expect_err("the ceiling fires before any bytes");
    match error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "the number of objects an update writes");
            assert_eq!(limit, 2);
        }
        other => panic!("expected Error::TooMany, got {other:?}"),
    }
    assert_eq!(
        edit.page_count().expect("the overlay still counts"),
        pages + 3,
        "nothing was lost: the ceiling stopped the save, not the edit"
    );
}

/// Open an encrypted fixture with its user password.
fn opened_encrypted(bytes: &[u8]) -> Document {
    Document::open_with_password(bytes, b"user").expect("the fixture opens with its user password")
}

/// Add a page, save, and reopen with the same password: the appended objects
/// have to decrypt with the key the base's encryption dictates.
fn encrypted_round_trip(bytes: &[u8], expected: &str) {
    let base = opened_encrypted(bytes);
    let pages = base.page_count().expect("the base has pages");
    let first_page_before = base
        .extract_text(&base.page(0).expect("the first page reads"))
        .expect("the first page's text extracts");
    let mut edit = MutableDocument::new(base);
    edit.add_page(format!("BT /F1 18 Tf 72 700 Td ({expected}) Tj ET"))
        .expect("the page is added");
    let saved = edit.save_incremental().expect("the edit saves");

    assert!(
        saved.starts_with(bytes),
        "the saved bytes start with the base bytes"
    );
    let appended = String::from_utf8_lossy(&saved[bytes.len()..]).to_string();
    assert!(
        !appended.contains(expected),
        "the appended page's text is not in the clear:\n{appended}"
    );

    let reopened = opened_encrypted(&saved[..]);
    assert_eq!(
        reopened.page_count().expect("the saved file counts"),
        pages + 1,
        "the page is there after reopening"
    );
    assert_eq!(
        reopened
            .extract_text(&reopened.page(0).expect("the first page reads"))
            .expect("the first page's text extracts"),
        first_page_before,
        "the base pages still decrypt to what they did"
    );
    assert_eq!(
        reopened
            .extract_text(&reopened.page(pages).expect("the added page is last"))
            .expect("the added page's text extracts"),
        expected,
        "the appended page decrypts to its own text"
    );
}

#[test]
fn an_r4_aes_base_round_trips_through_the_save() {
    const ENCRYPTED: &[u8] = include_bytes!("fixtures/encrypted-r4-aes.pdf");
    encrypted_round_trip(ENCRYPTED, "added to an rc4 and aes revision 4 file");
}

#[test]
fn an_r4_rc4_base_round_trips_through_the_save() {
    const ENCRYPTED: &[u8] = include_bytes!("fixtures/encrypted-r4-rc4.pdf");
    encrypted_round_trip(ENCRYPTED, "added to a revision 4 rc4 file");
}

#[test]
fn an_r6_aes256_base_round_trips_through_the_save() {
    const ENCRYPTED: &[u8] = include_bytes!("fixtures/encrypted-r6.pdf");
    encrypted_round_trip(ENCRYPTED, "added to a revision 6 file");
}

// ---------------------------------------------------------------- external reader

/// Where a test writes its scratch files, under the target directory.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // Empty, so a previous run's renders cannot be mistaken for this one's.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch directory");
    dir
}

/// Whether a program is on `PATH`, so the external check can skip rather than
/// fail on a machine that has no PDF engines installed.
fn on_path(program: &str) -> bool {
    std::process::Command::new(program)
        .arg("-v")
        .output()
        .is_ok()
}

/// The darkest sample in a binary PNM (`P5` gray or `P6` colour), after its
/// header — 255 means the page is blank, anything lower means ink.
fn darkest_in_pnm(bytes: &[u8]) -> u8 {
    let mut fields = 0;
    let mut index = 0;
    while fields < 4 && index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b'#' {
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        fields += 1;
    }
    index += 1;
    bytes[index.min(bytes.len())..]
        .iter()
        .copied()
        .min()
        .unwrap_or(255)
}

/// Run one external renderer over `path`'s page `page` and return the bytes it
/// wrote, discovering the file by prefix rather than guessing how the tool pads
/// page numbers.
fn render(tool: &str, path: &std::path::Path, page: usize, directory: &std::path::Path) -> Vec<u8> {
    let prefix = directory.join(tool);
    let run = match tool {
        "pdftoppm" => std::process::Command::new("pdftoppm")
            .args([
                "-r",
                "72",
                "-f",
                &page.to_string(),
                "-l",
                &page.to_string(),
                "-gray",
            ])
            .arg(path)
            .arg(&prefix)
            .output(),
        _ => std::process::Command::new("mutool")
            .args(["draw", "-r", "72", "-o"])
            .arg(directory.join("mutool.pnm"))
            .arg(path)
            .arg(page.to_string())
            .output(),
    }
    .expect("the tool runs");
    assert!(
        run.status.success(),
        "{tool} rejected the saved file: status {:?}\nstdout: {}\nstderr: {}",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );

    let mut written: Vec<std::path::PathBuf> = std::fs::read_dir(directory)
        .expect("the scratch directory lists")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|candidate| {
            candidate
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(tool) && !name.ends_with(".pdf"))
        })
        .collect();
    written.sort();
    let file = written
        .first()
        .unwrap_or_else(|| panic!("{tool} wrote no output into {}", directory.display()));
    std::fs::read(file).expect("the rendered file reads")
}

#[test]
fn poppler_and_mupdf_render_the_saved_file() {
    let tools: Vec<&str> = ["pdftoppm", "mutool"]
        .into_iter()
        .filter(|tool| on_path(tool))
        .collect();
    if tools.is_empty() {
        println!(
            "skipped: neither pdftoppm nor mutool is on PATH (the oracle job has both; \
             finding (8) in the plan says a developer machine has neither)"
        );
        return;
    }

    let base = opened();
    let pages = base.page_count().expect("text.pdf has pages");
    let mut edit = MutableDocument::new(base);
    edit.add_page(b"BT /F1 24 Tf 72 700 Td (added, and visible) Tj ET")
        .expect("the page is added");
    let saved = edit.save_incremental().expect("the edit saves");
    let directory = scratch("external-reader");
    let path = directory.join("edited.pdf");
    std::fs::write(&path, &saved).expect("the saved file is written");

    // The page the edit added, rendered by a program that has never seen this
    // crate: an appended section a third-party reader rejects is not a save.
    for tool in &tools {
        let darkest = darkest_in_pnm(&render(tool, &path, pages + 1, &directory));
        println!(
            "{tool} rendered page {} of the saved file: darkest {darkest} of 255, {} bytes appended",
            pages + 1,
            saved.len() - TEXT.len()
        );
        assert!(
            darkest < 250,
            "{tool} rendered a blank page for the added page: darkest {darkest} of 255"
        );
    }
}

#[test]
fn the_pnm_reader_finds_ink_and_clears_blank_pages() {
    // The external check's own oracle: the header parse is what decides "blank",
    // so it is tested without an engine — a blank gray page and an inked one.
    let blank = b"P5\n4 2\n255\n\xff\xff\xff\xff\xff\xff\xff\xff".to_vec();
    assert_eq!(darkest_in_pnm(&blank), 255, "a blank page has no ink");
    let inked = b"P5\n4 2\n255\n\xff\xff\xff\xff\x00\xff\xff\xff".to_vec();
    assert_eq!(darkest_in_pnm(&inked), 0, "one black pixel is ink");
    let comment = b"P6\n# written by a tool\n2 1\n255\n\x10\x20\x30\x40\x50\x60".to_vec();
    assert_eq!(
        darkest_in_pnm(&comment),
        0x10,
        "a comment line is skipped, and colour is read the same way"
    );
}

// --- Objective 8: forms filling and annotation authoring (rank 12, ADR 0006) ---

/// The form fixture: a text field at `Name.First` under a `/Kids` node (the
/// `/FT` and `/DA` live on the parent), a checkbox `Agree` whose `/AP /N`
/// carries `/Off` (grey) and `/On` (green), and a signature field `Seal`.
const FORMS_FILL: &[u8] = include_bytes!("fixtures/forms-fill.pdf");

fn forms_opened() -> Document {
    Document::open(FORMS_FILL).expect("forms-fill.pdf opens")
}

/// The `/AcroForm` dictionary of an opened document, resolved.
fn acro_form(document: &Document) -> pdf2::Dictionary {
    let catalog = document.catalog().expect("catalog");
    match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
        Some(Object::Reference(id)) => match document.get_object(*id).expect("acro") {
            Object::Dictionary(dict) => dict,
            other => panic!("/AcroForm is {other:?}"),
        },
        other => panic!("/AcroForm is {other:?}"),
    }
}

#[test]
fn a_default_value_writes_dv_without_changing_v_or_appearances() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_default("Name.First", "Grace")
        .expect("text default");
    edit.set_default("Choice", "Beta").expect("choice default");
    edit.set_default("Agree", "On").expect("button default");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "setting /DV does not ask for regeneration"
    );
    let name = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(name.value, Some(FieldValue::Text(String::new())));
    assert_eq!(name.default, Some(FieldValue::Text("Grace".into())));
    let choice = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(choice.value, Some(FieldValue::Text(String::new())));
    assert_eq!(choice.default, Some(FieldValue::Text("Beta".into())));
    let agree = pdf2::field(&document, "Agree")
        .expect("lookup")
        .expect("Agree");
    assert_eq!(agree.value, Some(FieldValue::Name("Off".into())));
    assert_eq!(agree.default, Some(FieldValue::Name("On".into())));

    let mut edit = MutableDocument::new(forms_opened());
    let unknown = edit
        .set_default("NoSuchField", "x")
        .expect_err("unknown field");
    assert!(unknown.to_string().contains("NoSuchField"), "{unknown}");
    let signature = edit.set_default("Seal", "x").expect_err("signature");
    assert!(signature.to_string().contains("Seal"), "{signature}");
    let state = edit
        .set_default("Agree", "Nope")
        .expect_err("unknown button state");
    assert!(state.to_string().contains("Agree"), "{state}");
}

#[test]
fn set_field_read_only_toggles_the_ff_bit_and_reopens() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_read_only("Name.First", true)
        .expect("set read-only");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(field.flags & 1, 1, "read-only bit set");
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_read_only("Name.First", false)
        .expect("clear read-only");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(field.flags & 1, 0, "read-only bit clear");
    assert!(edit.set_field_read_only("Missing", true).is_err());
}

#[test]
fn a_text_fill_round_trips_through_the_incremental_save() {
    // Set a value, save incrementally (ADR 0006), reopen the appended bytes:
    // the field reads back what was written. This is the round trip the forms
    // plan's acceptance names, asserted at the crate's own exit criterion.
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Name.First", "Ada", None).expect("fill text");
    let saved = edit.save_incremental().expect("save");

    let document = Document::open(saved).expect("the saved file opens");
    let field = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(
        field.value,
        Some(FieldValue::Text("Ada".into())),
        "/V reads back what was set"
    );
}

#[test]
fn a_multiline_text_fill_wraps_lines_into_its_appearance() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Notes", "Line one\nLine two", None)
        .expect("multiline");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "a multi-line appearance is regenerated"
    );
    let field = pdf2::field(&document, "Notes")
        .expect("lookup")
        .expect("Notes");
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    let Some(Object::Reference(id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let Object::Stream(stream) = document.get_object(*id).expect("stream") else {
        panic!("expected appearance stream");
    };
    let content = String::from_utf8_lossy(stream.data());
    assert!(content.contains("(Line one) Tj"), "{content}");
    assert!(content.contains("(Line two) Tj"), "{content}");
}

#[test]
fn a_comb_text_fill_places_characters_in_cells() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Code", "AB12", None).expect("comb");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "a comb appearance is regenerated"
    );
    let field = pdf2::field(&document, "Code")
        .expect("lookup")
        .expect("Code");
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    let Some(Object::Reference(id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let Object::Stream(stream) = document.get_object(*id).expect("stream") else {
        panic!("expected appearance stream");
    };
    let content = String::from_utf8_lossy(stream.data());
    for glyph in ["(A) Tj", "(B) Tj", "(1) Tj", "(2) Tj"] {
        assert!(content.contains(glyph), "comb missing {glyph}: {content}");
    }
}

#[test]
fn a_choice_fill_draws_the_selected_option_display() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Choice", "alpha", None).expect("choice");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "a choice appearance is regenerated"
    );
    let field = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    let Some(Object::Reference(id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let Object::Stream(stream) = document.get_object(*id).expect("stream") else {
        panic!("expected appearance stream");
    };
    let content = String::from_utf8_lossy(stream.data());
    assert!(content.contains("(Alpha display) Tj"), "{content}");
}

#[test]
fn a_button_fill_writes_v_and_as_and_reads_back() {
    // A button fill chooses a state that already exists in the document's
    // `/AP /N`, so `/V` is the name and each widget carrying that state gets
    // `/AS` — no appearance regeneration.
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_button("Agree", "On").expect("fill button");
    let saved = edit.save_incremental().expect("save");

    let document = Document::open(saved).expect("the saved file opens");
    let field = pdf2::field(&document, "Agree")
        .expect("lookup")
        .expect("Agree");
    assert_eq!(
        field.value,
        Some(FieldValue::Name("On".into())),
        "the field's /V is the chosen state"
    );
    assert_eq!(
        field.widgets[0].dict.get(b"AS").and_then(Object::as_name),
        Some(b"On".as_slice()),
        "the widget's /AS is the chosen state"
    );
}

#[test]
fn a_supported_text_fill_regenerates_the_appearance_without_need_appearances() {
    // The fixture carries /DA /Helv 12 Tf 0 g and /AcroForm /DR /Font /Helv,
    // so set_text writes a Form XObject appearance and does not ask a viewer
    // to regenerate it.
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Name.First", "Ada", None).expect("fill text");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "regenerated appearance does not set /NeedAppearances"
    );
    let field = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(field.value, Some(FieldValue::Text("Ada".into())));
    let widget = &field.widgets[0];
    let ap = widget
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("widget /AP");
    let Some(Object::Reference(stream_id)) = ap.get(b"N") else {
        panic!(
            "expected an indirect appearance stream, got {:?}",
            ap.get(b"N")
        );
    };
    let Object::Stream(stream) = document.get_object(*stream_id).expect("appearance") else {
        panic!("expected a stream");
    };
    let content = String::from_utf8_lossy(stream.data());
    assert!(content.contains("/Tx BMC"), "{content}");
    assert!(content.contains("/Helv 12 Tf 0 g"), "{content}");
    assert!(content.contains("(Ada) Tj"), "{content}");

    // A button fill's appearances are authored by the document and leaves
    // the flag alone.
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_button("Agree", "On").expect("fill button");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        None,
        "a button-only fill leaves /NeedAppearances alone"
    );

    // Some(true) preserves the old hand-off explicitly and writes no AP.
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Name.First", "Ada", Some(true))
        .expect("fill text");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        Some(&Object::Boolean(true))
    );
    let field = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert!(field.widgets[0].dict.get(b"AP").is_none());

    // A field with no /DA falls back to the hand-off.
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Bare", "x", None).expect("bare fill");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    assert_eq!(
        acro_form(&document).get(b"NeedAppearances"),
        Some(&Object::Boolean(true)),
        "no /DA keeps the /NeedAppearances fallback"
    );

    // Some(false) refuses when the field cannot regenerate.
    let mut edit = MutableDocument::new(forms_opened());
    let error = edit
        .set_text("Bare", "x", Some(false))
        .expect_err("no /DA and regeneration demanded");
    assert!(error.to_string().contains("Bare"), "{error}");
}

#[test]
fn a_filled_form_survives_a_second_incremental_save() {
    // The write side has to compose with the chained-save model the edit
    // tests already prove for pages: fill, save, reopen, add a page, save
    // again, and the field is still filled.
    let first = {
        let mut edit = MutableDocument::new(forms_opened());
        edit.set_text("Name.First", "Ada", None).expect("fill text");
        edit.set_button("Agree", "On").expect("fill button");
        edit.save_incremental().expect("the first save")
    };

    let second = {
        let base = Document::open(&first[..]).expect("the first save opens");
        let mut edit = MutableDocument::new(base);
        edit.add_page(b"").expect("a page is added");
        edit.save_incremental().expect("the second save")
    };

    assert!(
        second.starts_with(&first[..]),
        "each save appends to what it opened"
    );
    let reopened = Document::open(&second[..]).expect("the second save opens");
    let text = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(
        text.value,
        Some(FieldValue::Text("Ada".into())),
        "the text fill survives the second update"
    );
    let button = pdf2::field(&reopened, "Agree")
        .expect("lookup")
        .expect("Agree");
    assert_eq!(
        button.value,
        Some(FieldValue::Name("On".into())),
        "the button fill survives the second update"
    );
}

#[test]
fn the_form_refusals_each_name_the_field() {
    // Each refusal names the field, so a caller can tell which one failed.
    let mut edit = MutableDocument::new(forms_opened());

    let unknown = edit
        .set_text("NoSuchField", "x", None)
        .expect_err("unknown name");
    assert!(unknown.to_string().contains("NoSuchField"), "{unknown}");

    let button = edit
        .set_text("Agree", "x", None)
        .expect_err("set_text on a button");
    assert!(button.to_string().contains("Agree"), "{button}");

    let state = edit
        .set_button("Agree", "Nope")
        .expect_err("a state the /AP does not carry");
    assert!(state.to_string().contains("Agree"), "{state}");

    let signature = edit
        .set_text("Seal", "x", None)
        .expect_err("a signature field");
    assert!(signature.to_string().contains("Seal"), "{signature}");
}

#[test]
fn a_text_value_outside_pdfdocencoding_is_written_utf16_with_a_bom() {
    // The encoding rule (7.9.2): PDFDocEncoding when every character has a
    // byte for it, UTF-16BE behind a FE FF BOM otherwise.
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_text("Name.First", "日本語", None)
        .expect("fill text");
    let document = Document::open(edit.save_incremental().expect("save")).expect("opens");
    let field = pdf2::field(&document, "Name.First")
        .expect("field")
        .expect("found");
    let dict = field.dict(&document).expect("dict");
    let string = dict.get(b"V").and_then(Object::as_string).expect("/V");
    assert_eq!(
        &string.as_bytes()[..2],
        &[0xFE, 0xFF],
        "a value with no PDFDocEncoding form is UTF-16BE behind a BOM"
    );
    assert_eq!(string.text_value(), "日本語", "and reads back");
}

#[test]
fn set_field_no_export_toggles_bit_three_and_preserves_other_flags() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_required("Name.First", true)
        .expect("required");
    edit.set_field_no_export("Name.First", true)
        .expect("no-export");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("field");
    assert!(field.is_required());
    assert!(field.is_no_export());
    assert_eq!(field.flags & 6, 6);

    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_no_export("Name.First", true)
        .expect("no-export");
    edit.set_field_no_export("Name.First", false)
        .expect("clear no-export");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("field");
    assert_eq!(field.flags & 4, 0);
    assert!(edit.set_field_no_export("Missing", true).is_err());
}

#[test]
fn choice_options_read_export_and_display_strings() {
    let document = forms_opened();
    let choice = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    let options = choice.choices(&document).expect("choices");
    assert_eq!(
        options,
        vec![
            pdf2::ChoiceOption {
                export: "alpha".to_owned(),
                display: "Alpha display".to_owned(),
            },
            pdf2::ChoiceOption {
                export: "Beta".to_owned(),
                display: "Beta".to_owned(),
            },
        ]
    );
    let text = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("text");
    assert!(text.choices(&document).expect("text choices").is_empty());
}

#[test]
fn set_field_required_toggles_bit_two_and_preserves_read_only() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_read_only("Name.First", true)
        .expect("read-only");
    edit.set_field_required("Name.First", true)
        .expect("required");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("field");
    assert!(field.is_read_only());
    assert!(field.is_required());
    assert!(!field.is_no_export());
    assert_eq!(field.flags & 3, 3);

    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_required("Name.First", true)
        .expect("required");
    edit.set_field_required("Name.First", false)
        .expect("clear required");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("field");
    assert_eq!(field.flags & 3, 0);
    assert!(edit.set_field_required("Missing", true).is_err());
}

#[test]
fn text_field_multiline_and_comb_flags_round_trip() {
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_multiline("Name.First", true)
        .expect("multiline");
    edit.set_field_comb("Name.First", true).expect("comb");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("field");
    assert!(field.is_multiline());
    assert!(field.is_comb());
    assert!(!field.is_password());
    assert!(!field.is_editable());
    assert!(!field.is_multi_select());
    assert_eq!(field.max_length(&reopened).expect("max length"), None);
    let mut edit = MutableDocument::new(forms_opened());
    edit.set_field_multiline("Name.First", true)
        .expect("multiline");
    edit.set_field_multiline("Name.First", false)
        .expect("clear multiline");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let field = pdf2::field(&reopened, "Name.First")
        .expect("lookup")
        .expect("field");
    assert!(!field.is_multiline());
    assert!(edit.set_field_comb("Missing", true).is_err());
}

#[test]
fn set_page_labels_writes_a_number_tree_that_reopens() {
    let mut edit = MutableDocument::new(opened());
    edit.add_page(b"").expect("add page 2");
    edit.add_page(b"").expect("add page 3");
    let ranges = [
        pdf2::PageLabelRange {
            start: 0,
            style: Some("D".into()),
            prefix: Some("p-".into()),
            first: 1,
        },
        pdf2::PageLabelRange {
            start: 2,
            style: Some("R".into()),
            prefix: Some("A-".into()),
            first: 4,
        },
    ];
    edit.set_page_labels(&ranges).expect("set labels");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        reopened.page_labels().expect("labels"),
        ["p-1", "p-2", "A-IV"]
    );
    assert!(MutableDocument::new(opened()).set_page_labels(&[]).is_err());
    let bad = [pdf2::PageLabelRange {
        start: 3,
        style: None,
        prefix: None,
        first: 1,
    }];
    assert!(
        MutableDocument::new(opened())
            .set_page_labels(&bad)
            .is_err()
    );
}

#[test]
fn attach_file_writes_embedded_files_that_reopen() {
    let mut edit = MutableDocument::new(opened());
    edit.attach_file("b.txt", b"second", Some("Second file"))
        .expect("attach b");
    edit.attach_file("a.txt", b"first", None).expect("attach a");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopens");
    let files = reopened.embedded_files().expect("files");
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].name, "a.txt");
    assert_eq!(files[1].name, "b.txt");
    assert_eq!(files[1].description.as_deref(), Some("Second file"));
    assert_eq!(reopened.embedded_file_data(&files[0]).expect("a"), b"first");
    assert_eq!(
        reopened.embedded_file_data(&files[1]).expect("b"),
        b"second"
    );
    let mut duplicate = MutableDocument::new(opened());
    duplicate.attach_file("a.txt", b"one", None).expect("first");
    assert!(duplicate.attach_file("a.txt", b"two", None).is_err());
    assert!(
        MutableDocument::new(opened())
            .attach_file("", b"x", None)
            .is_err()
    );
}
