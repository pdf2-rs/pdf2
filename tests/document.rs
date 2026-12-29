//! Opening a PDF 2.0 file through a classic cross-reference table (Q3, M3).
//!
//! `tests/fixtures/classic-xref.pdf` is a hand-written file with two
//! cross-reference sections: the original table plus an incremental update that
//! re-points object 3 and adds object 4. Reading it proves header sniffing,
//! `startxref`, subsections, the `/Prev` chain, lazy object fetch and that the
//! newest entry for an object number wins.

use pdf2::{Document, Error, Object, ObjectId};
use std::assert_matches;
use std::io::Write;

const FIXTURE: &[u8] = include_bytes!("fixtures/classic-xref.pdf");

/// Build a small classic-xref PDF around `objects` with the given extra trailer
/// keys, computing every offset itself.
fn pdf_with_trailer(objects: &[&str], trailer_keys: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} {trailer_keys} >>\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn fixture() -> Document {
    Document::open(FIXTURE).expect("classic-xref.pdf opens")
}

#[test]
fn extensions_dictionary_reads_developer_entries() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Extensions << /X << /BaseVersion /2.0 >> /ADBE << /BaseVersion /1.7 /ExtensionLevel 3 >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let entries = document.extensions().expect("extensions");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].developer, "ADBE");
    assert_eq!(entries[0].base_version.as_deref(), Some("1.7"));
    assert_eq!(entries[0].extension_level, Some(3));
    assert_eq!(entries[1].developer, "X");
    assert_eq!(entries[1].base_version.as_deref(), Some("2.0"));
    assert_eq!(entries[1].extension_level, None);
    let plain = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let plain = Document::open(pdf_with_trailer(&plain, "/Root 1 0 R")).expect("opens");
    assert!(plain.extensions().expect("extensions").is_empty());
}

#[test]
fn linearization_dictionary_is_read_from_the_first_object() {
    let objects = [
        "<< /Linearized 1 /L 4096 /O 3 /E 2048 /N 1 /T 3800 /H [1024 128] >>",
        "<< /Type /Catalog /Pages 3 0 R >>",
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 10 10] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 2 0 R")).expect("opens");
    let linear = document
        .linearization()
        .expect("linearization")
        .expect("present");
    assert_eq!(linear.version, 1);
    assert_eq!(linear.file_length, Some(4096));
    assert_eq!(linear.first_page_object, Some(3));
    assert_eq!(linear.first_page_end, Some(2048));
    assert_eq!(linear.page_count, Some(1));
    assert_eq!(linear.main_xref_offset, Some(3800));
    assert_eq!(linear.hint_offset, Some(1024));
    assert_eq!(
        Document::open(std::fs::read("tests/fixtures/text.pdf").expect("fixture"))
            .expect("opens")
            .linearization()
            .expect("linearization"),
        None
    );
}

#[test]
fn trailer_identifiers_are_read_from_the_id_array() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let absent = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    assert_eq!(absent.identifier(), None);
    let rejected =
        Document::open(pdf_with_trailer(&objects, "/Root 1 0 R /ID [(only-one)]")).expect("opens");
    assert_eq!(rejected.identifier(), None);
    let bytes = pdf_with_trailer(&objects, "/Root 1 0 R /ID [<00112233> <aabbccdd>]");
    let document = Document::open(bytes).expect("opens");
    let id = document.identifier().expect("two identifiers");
    assert_eq!(id.permanent, vec![0x00, 0x11, 0x22, 0x33]);
    assert_eq!(id.changing, vec![0xaa, 0xbb, 0xcc, 0xdd]);
}

#[test]
fn the_header_version_is_detected() {
    assert_eq!(fixture().version(), "2.0");
}

#[test]
fn the_trailer_and_root_are_reachable() {
    let document = fixture();
    assert_eq!(document.trailer().get(b"Size"), Some(&Object::Integer(5)));
    assert_eq!(
        document.trailer().get(b"Root"),
        Some(&Object::reference(ObjectId::new(1, 0)))
    );
    let catalog = document.catalog().expect("catalog");
    let catalog = catalog.as_dict().expect("catalog is a dictionary");
    assert_eq!(catalog.get(b"Type"), Some(&Object::name("Catalog")));
    assert_eq!(
        catalog.get(b"Pages"),
        Some(&Object::reference(ObjectId::new(2, 0)))
    );
}

#[test]
fn objects_are_fetched_by_id_and_cached() {
    let document = fixture();
    let pages = document.get_object(ObjectId::new(2, 0)).expect("pages");
    let pages = pages.as_dict().expect("dictionary");
    assert_eq!(pages.get(b"Type"), Some(&Object::name("Pages")));
    assert_eq!(pages.get(b"Count"), Some(&Object::Integer(1)));
    // A second fetch returns the cached value.
    assert_eq!(
        document.get_object(ObjectId::new(2, 0)).expect("cached"),
        Object::Dictionary(pages.clone())
    );
    assert!(document.contains_object(2));
}

#[test]
fn the_prev_chain_supplies_objects_the_newest_section_omits() {
    let document = fixture();
    // Object 1 and 2 are only in the first table, reachable through /Prev.
    assert_eq!(
        document
            .get_object_by_number(1)
            .expect("object 1 from /Prev")
            .as_dict()
            .and_then(|dict| dict.get(b"Type")),
        Some(&Object::name("Catalog"))
    );
    assert!(document.get_object_by_number(2).is_ok());
}

#[test]
fn the_newest_section_wins_for_a_repainted_object() {
    let document = fixture();
    let page = document.get_object_by_number(3).expect("page");
    let page = page.as_dict().expect("dictionary");
    assert_eq!(
        page.get(b"Contents"),
        Some(&Object::reference(ObjectId::new(4, 0))),
        "the incremental update adds /Contents to the page"
    );
    assert_eq!(
        page.get(b"MediaBox"),
        Some(&Object::array([
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(612),
            Object::Integer(792)
        ]))
    );
}

#[test]
fn a_stream_object_is_fetched_with_its_payload() {
    let document = fixture();
    let object = document.get_object_by_number(4).expect("stream");
    let stream = object.as_stream().expect("stream object");
    assert_eq!(stream.data(), b"BT /F1 24 Tf 72 700 Td (Incremental) Tj ET");
    assert_eq!(stream.dict().get(b"Length"), Some(&Object::Integer(42)));
}

#[test]
fn free_and_unknown_objects_report_errors() {
    let document = fixture();
    assert!(
        document.get_object_by_number(0).is_err(),
        "object 0 is free"
    );
    assert_eq!(
        document
            .get_object(ObjectId::new(0, 65535))
            .expect("a reference to a free object is null"),
        Object::Null
    );
    assert!(!document.contains_object(0));
    assert!(document.get_object_by_number(99).is_err());
    // A stale generation still resolves, as every real reader does: only the
    // object number selects the entry.
    assert_eq!(
        document
            .get_object(ObjectId::new(2, 7))
            .expect("stale generation"),
        document
            .get_object(ObjectId::new(2, 0))
            .expect("current generation")
    );
}

#[test]
fn a_file_can_be_opened_from_a_path() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/classic-xref.pdf"
    );
    let document = Document::open_path(path).expect("open_path");
    assert_eq!(document.version(), "2.0");
}

#[test]
fn a_hand_built_file_opens_too() {
    let bytes = pdf_with_trailer(&["<< /Type /Catalog >>"], "/Root 1 0 R");
    let document = Document::open(bytes).expect("open");
    assert_eq!(
        document.catalog().expect("catalog"),
        Object::Dictionary({
            let mut dict = pdf2::Dictionary::new();
            dict.insert("Type", Object::name("Catalog"));
            dict
        })
    );
}

#[test]
fn unsupported_features_are_reported_not_misread() {
    let encrypted = pdf_with_trailer(&["<< /Type /Catalog >>"], "/Root 1 0 R /Encrypt 1 0 R");
    assert_matches!(Document::open(encrypted), Err(Error::Malformed { .. }));

    // A startxref that points at an object that is not a cross-reference stream
    // is recovered by scanning, not misread: the file opens and reports that
    // repair ran, rather than guessing a table that is not there.
    let mut xref_stream = b"%PDF-2.0\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".to_vec();
    let offset = xref_stream.len();
    xref_stream.extend_from_slice(b"9 0 obj\n<< /Type /XRef /Size 10 /Root 1 0 R >>\nendobj\n");
    xref_stream.extend_from_slice(format!("startxref\n{offset}\n%%EOF\n").as_bytes());
    let document = Document::open(xref_stream).expect("recovered by scanning");
    assert!(
        document.repaired(),
        "a startxref that misses the stream is recovered, not misread"
    );
}

#[test]
fn a_shifted_xref_subsection_is_rebuilt() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let mut shifted = pdf_with_trailer(&objects, "/Root 1 0 R");
    let at = shifted
        .windows(7)
        .position(|window| window == b"xref\n0 ")
        .expect("xref subsection");
    shifted[at + 5] = b'1';
    let document = Document::open(shifted).expect("recovered by scanning");
    assert!(document.repaired(), "a shifted subsection is repaired");
    assert_eq!(
        document
            .catalog()
            .expect("catalog")
            .as_dict()
            .and_then(|dict| dict.get(b"Type")),
        Some(&Object::name("Catalog"))
    );
}

#[test]
fn a_damaged_prev_chain_is_recovered() {
    // Repoint /Prev at an offset that is not an xref table. The normal chain
    // read fails, but the objects are intact, so a scan rebuilds the file and
    // reports that repair ran rather than refusing it.
    let mut broken = FIXTURE.to_vec();
    let needle = b"/Prev 186";
    let at = broken
        .windows(needle.len())
        .position(|window| window == needle)
        .expect("/Prev in the fixture");
    broken[at..at + needle.len()].copy_from_slice(b"/Prev 187");
    let document = Document::open(broken).expect("recovered by scanning");
    assert!(
        document.repaired(),
        "a damaged /Prev is recovered, not refused"
    );
}

#[test]
fn structurally_broken_files_are_recovered_or_refused() {
    // No header: there is nothing to rebuild from, so it is still an error.
    let mut no_header = FIXTURE.to_vec();
    no_header[..5].copy_from_slice(b"%PDX-");
    assert!(Document::open(no_header).is_err());

    // A file whose only `startxref` is damaged: the objects are intact, so a
    // scan rebuilds the cross-reference and the file opens, reported as repaired.
    let mut no_startxref = pdf_with_trailer(&["<< /Type /Catalog >>"], "/Root 1 0 R");
    let at = no_startxref
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("startxref");
    no_startxref[at..at + 9].copy_from_slice(b"startxrxf");
    let document = Document::open(no_startxref).expect("recovered by scanning");
    assert!(document.repaired(), "a damaged startxref is recovered");

    // PDF 1.x is the format of almost every real file: it must open.
    let mut one_x = FIXTURE.to_vec();
    one_x[..8].copy_from_slice(b"%PDF-1.7");
    assert!(Document::open(one_x).is_ok(), "1.x must open");

    let mut wrong_version = FIXTURE.to_vec();
    wrong_version[..8].copy_from_slice(b"%PDF-3.0");
    assert!(
        Document::open(wrong_version).is_err(),
        "3.x is not understood"
    );
}

#[test]
fn every_truncation_of_the_fixture_is_handled() {
    for end in 0..FIXTURE.len() {
        // Opening may succeed or fail; it must never panic.
        let _ = Document::open(&FIXTURE[..end]);
    }
    assert!(Document::open(FIXTURE).is_ok());
}

#[test]
fn every_single_byte_mutation_is_handled() {
    // Spot-check a spread of offsets rather than all 621 bytes times 256 values.
    for offset in (0..FIXTURE.len()).step_by(7) {
        for replacement in *b"X\n0" {
            let mut mutated = FIXTURE.to_vec();
            mutated[offset] = replacement;
            let _ = Document::open(mutated);
        }
    }
}

#[test]
fn outlines_read_the_bookmark_tree() {
    let bytes = std::fs::read("corpus/tier-a/bug_jpx.pdf").expect("read");
    let document = pdf2::Document::open(bytes).expect("open");
    let outlines = document.outlines().expect("outlines");
    assert_eq!(outlines.len(), 1, "one top-level bookmark");
    assert_eq!(outlines[0].title, "Blank Page");
    // The item's /A is a GoTo to [13 0 R /XYZ 0 792 null]; object 13 is the
    // only page, so the destination resolves to page index 0.
    let destination = outlines[0]
        .destination
        .as_ref()
        .expect("the bookmark carries a destination");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.page_ref, Some(pdf2::ObjectId::new(13, 0)));
    assert_eq!(destination.kind, pdf2::DestinationKind::Xyz);
}

#[test]
fn indirect_destination_arrays_resolve_for_outlines_and_links() {
    // Object 6 is the destination array; the outline `/Dest` and the link
    // `/GoTo` action both reference it indirectly.
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [7 0 R] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (Indirect) /Dest 6 0 R >>",
        "[3 0 R /Fit]",
        "<< /Type /Annot /Subtype /Link /Rect [1 1 5 5] /A 8 0 R >>",
        "<< /S /GoTo /D 6 0 R >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let outlines = document.outlines().expect("outlines");
    let destination = outlines[0].destination.as_ref().expect("outline dest");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
    let page = document.page(0).expect("page");
    let links = document.links_on(&page).expect("links");
    match &links[0].action {
        pdf2::LinkAction::GoTo(destination) => {
            assert_eq!(destination.page, Some(0));
            assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
        }
        other => panic!("expected GoTo, got {other:?}"),
    }
}

#[test]
fn shared_outline_subtrees_are_refused_not_expanded() {
    // Every level has two siblings whose /First points at the same next
    // level: the walk would visit 2^18 items without a total-node ceiling.
    let levels = 18_usize;
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /Type /Outlines /First 5 0 R >>".into(),
    ];
    for level in 0..levels {
        let first = 5 + level * 2;
        let next = first + 1;
        let child = if level + 1 < levels {
            format!(" /First {} 0 R", first + 2)
        } else {
            String::new()
        };
        objects.push(format!("<< /Title (A) /Next {next} 0 R{child} >>"));
        objects.push(format!("<< /Title (B){child} >>"));
    }
    let borrowed: Vec<&str> = objects.iter().map(String::as_str).collect();
    let document = Document::open(pdf_with_trailer(&borrowed, "/Root 1 0 R")).expect("opens");
    let error = document
        .outlines()
        .expect_err("the shared outline tree is refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "outline tree nodes",
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn structured_xmp_metadata_fields_are_read_and_absent_when_missing() {
    let xmp = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description \
xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/' xmlns:xmp='http://ns.adobe.com/xap/1.0/'>\
<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>A &amp; B</rdf:li></rdf:Alt></dc:title>\
<dc:creator><rdf:Seq><rdf:li>Ada</rdf:li></rdf:Seq></dc:creator>\
<pdf:Producer>pdf2</pdf:Producer><xmp:CreateDate>2026-12-15T10:00:00Z</xmp:CreateDate>\
</rdf:Description></rdf:RDF></x:xmpmeta>";
    let stream = format!(
        "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{}\nendstream",
        xmp.len(),
        xmp
    );
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        stream.as_str(),
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let fields = document
        .metadata_fields()
        .expect("metadata")
        .expect("present");
    assert_eq!(fields.title.as_deref(), Some("A & B"));
    assert_eq!(fields.creator.as_deref(), Some("Ada"));
    assert_eq!(fields.producer.as_deref(), Some("pdf2"));
    assert_eq!(
        fields.creation_date.as_deref(),
        Some("2026-12-15T10:00:00Z")
    );
    assert_eq!(fields.modification_date, None);

    let plain =
        Document::open(std::fs::read("tests/fixtures/text.pdf").expect("fixture")).expect("opens");
    assert_eq!(plain.metadata_fields().expect("metadata"), None);
}

#[test]
fn oversized_metadata_is_refused_at_its_decode_bound() {
    let big = "a".repeat((1 << 20) + 1);
    let stream = format!(
        "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{}\nendstream",
        big.len(),
        big
    );
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        stream.as_str(),
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let error = document
        .metadata_fields()
        .expect_err("oversized metadata refused");
    assert!(
        matches!(error, Error::Limit { limit, .. } if limit == 1 << 20),
        "{error:?}"
    );
}

#[test]
fn an_outline_next_cycle_stops_at_the_repeated_item() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Outlines /First 5 0 R >>",
        "<< /Title (A) /Next 6 0 R >>",
        "<< /Title (B) /Next 5 0 R >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let outlines = document.outlines().expect("cycle stops");
    let titles: Vec<&str> = outlines.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, ["A", "B"]);
}

#[test]
fn page_labels_follow_number_tree_rules_and_styles() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /r /P (pre-) >> 2 << /S /D /St 5 >> 4 << /S /A /P (App-) >>] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R 7 0 R] /Count 5 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    assert_eq!(
        document.page_labels().expect("labels"),
        ["pre-i", "pre-ii", "5", "6", "App-A"]
    );
    let plain =
        Document::open(std::fs::read("tests/fixtures/text.pdf").expect("fixture")).expect("opens");
    assert!(plain.page_labels().expect("labels").is_empty());
}

#[test]
fn a_document_without_outlines_returns_an_empty_tree() {
    let bytes = std::fs::read("tests/fixtures/book.pdf").expect("read");
    let document = pdf2::Document::open(bytes).expect("open");
    assert!(document.outlines().expect("outlines").is_empty());
}

#[test]
fn links_read_the_uri_action_and_its_rectangle() {
    let bytes = std::fs::read("corpus/tier-a/alphatrans.pdf").expect("read");
    let document = pdf2::Document::open(bytes).expect("open");
    let links = document.links().expect("links");
    assert_eq!(links.len(), 1, "the document carries one link");
    let (page, link) = &links[0];
    assert_eq!(*page, 0, "the link sits on page 0");
    assert_eq!(link.rect, pdf2::Rect::new(2.83, 1.0, 19.0, 2.16));
    match &link.action {
        pdf2::LinkAction::Uri(uri) => assert_eq!(uri, "http://www.tcpdf.org"),
        other => panic!("expected a /URI action, got {other:?}"),
    }
}

#[test]
fn links_on_a_page_without_annotations_are_empty() {
    let bytes = std::fs::read("tests/fixtures/book.pdf").expect("read");
    let document = pdf2::Document::open(bytes).expect("open");
    let page = document.page(0).expect("page");
    assert!(document.links_on(&page).expect("links").is_empty());
}

#[test]
fn named_destinations_list_direct_and_name_tree_entries() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Dests << /Start [3 0 R /Fit] >> /Names << /Dests 4 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Names [(End) [3 0 R /XYZ 0 0 0]] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let named = document.named_destinations().expect("named destinations");
    let pairs: Vec<(&str, Option<usize>, pdf2::DestinationKind)> = named
        .iter()
        .map(|entry| {
            (
                entry.name.as_str(),
                entry.destination.page,
                entry.destination.kind,
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            ("End", Some(0), pdf2::DestinationKind::Xyz),
            ("Start", Some(0), pdf2::DestinationKind::Fit)
        ]
    );
}

#[test]
fn shared_name_tree_children_are_refused_not_expanded() {
    // A 2^18-node name tree (every /Kids entry points at the same next object
    // twice) would expand fully if only depth were bounded.
    let make = |catalog: &str| {
        let mut objects: Vec<String> = vec![
            catalog.into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        ];
        let levels = 18;
        for level in 0..levels {
            let number = 4 + level;
            let body = if level + 1 < levels {
                let child = number + 1;
                format!("<< /Kids [{child} 0 R {child} 0 R] >>")
            } else {
                "<< /Kids [] >>".into()
            };
            objects.push(body);
        }
        let borrowed: Vec<&str> = objects.iter().map(String::as_str).collect();
        Document::open(pdf_with_trailer(&borrowed, "/Root 1 0 R")).expect("opens")
    };
    let document = make("<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>");
    let error = document
        .embedded_files()
        .expect_err("the repeated name tree is refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "name tree nodes",
                ..
            }
        ),
        "{error:?}"
    );

    let document = make("<< /Type /Catalog /Pages 2 0 R /Dests 4 0 R /OpenAction /Start >>");
    let error = document
        .open_action()
        .expect_err("the repeated destination tree is refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "name tree nodes",
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn embedded_file_data_decodes_the_attachment_stream() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(attached.txt) 4 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Filespec /F (attached.txt) /EF << /F 5 0 R >> >>",
        "<< /Length 5 >>\nstream\nhello\nendstream",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 1);
    let data = document
        .embedded_file_data(&files[0])
        .expect("embedded file data");
    assert_eq!(data, b"hello");
}

#[test]
fn embedded_files_read_the_name_tree() {
    let bytes = std::fs::read("corpus/tier-a/encrypted-attachment.pdf").expect("read");
    let document = pdf2::Document::open_with_password(bytes, b"000000").expect("open");
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 1, "the document carries one attachment");
    let file = &files[0];
    assert_eq!(file.name, "attachment.pdf");
    assert_eq!(file.filename.as_deref(), Some("attachment.pdf"));
    assert_eq!(file.id, pdf2::ObjectId::new(9, 0), "the /Filespec object");
}

#[test]
fn open_action_resolves_arrays_actions_and_named_destinations() {
    // The two pages are objects 3 and 4; object 4 is page index 1.
    let base = [
        "<< /Type /Catalog /Pages 2 0 R /OpenAction [4 0 R /XYZ 0 792 null] >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ];
    let document = Document::open(pdf_with_trailer(&base, "/Root 1 0 R")).expect("opens");
    let action = document
        .open_action()
        .expect("open action")
        .expect("present");
    match action {
        pdf2::LinkAction::GoTo(destination) => {
            assert_eq!(destination.page, Some(1));
            assert_eq!(destination.kind, pdf2::DestinationKind::Xyz);
        }
        other => panic!("expected a GoTo destination, got {other:?}"),
    }

    let mut objects = base;
    objects[0] = "<< /Type /Catalog /Pages 2 0 R /OpenAction 5 0 R >>";
    let mut with_action = objects.to_vec();
    with_action.push("<< /S /GoTo /D [4 0 R /Fit] >>");
    let document = Document::open(pdf_with_trailer(&with_action, "/Root 1 0 R")).expect("opens");
    match document
        .open_action()
        .expect("open action")
        .expect("present")
    {
        pdf2::LinkAction::GoTo(destination) => {
            assert_eq!(destination.page, Some(1));
            assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
        }
        other => panic!("expected an indirect GoTo action, got {other:?}"),
    }

    let mut with_uri = base.to_vec();
    with_uri[0] = "<< /Type /Catalog /Pages 2 0 R \
/OpenAction << /S /URI /URI (https://example.org/) >> >>";
    let document = Document::open(pdf_with_trailer(&with_uri, "/Root 1 0 R")).expect("opens");
    match document
        .open_action()
        .expect("open action")
        .expect("present")
    {
        pdf2::LinkAction::Uri(uri) => assert_eq!(uri, "https://example.org/"),
        other => panic!("expected a URI action, got {other:?}"),
    }

    let mut with_named = base.to_vec();
    with_named[0] = "<< /Type /Catalog /Pages 2 0 R /Dests << /Start [4 0 R /FitH 0] >> \
/OpenAction (Start) >>";
    let document = Document::open(pdf_with_trailer(&with_named, "/Root 1 0 R")).expect("opens");
    match document
        .open_action()
        .expect("open action")
        .expect("present")
    {
        pdf2::LinkAction::GoTo(destination) => {
            assert_eq!(destination.page, Some(1));
            assert_eq!(destination.kind, pdf2::DestinationKind::FitHorizontally);
        }
        other => panic!("expected a named GoTo destination, got {other:?}"),
    }

    let bytes = std::fs::read("tests/fixtures/book.pdf").expect("read");
    let document = pdf2::Document::open(bytes).expect("open");
    assert_eq!(document.open_action().expect("open action"), None);
}

#[test]
fn links_read_indirect_actions_and_dest_arrays() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
/Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] /A 6 0 R >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 40 50 60] /Dest [3 0 R /Fit] >>",
        "<< /S /URI /URI (https://example.org/link) >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.links_on(&page).expect("links");
    assert_eq!(links.len(), 2);
    match &links[0].action {
        pdf2::LinkAction::Uri(uri) => assert_eq!(uri, "https://example.org/link"),
        other => panic!("expected an indirect URI action, got {other:?}"),
    }
    match &links[1].action {
        pdf2::LinkAction::GoTo(destination) => {
            assert_eq!(destination.page, Some(0));
            assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
        }
        other => panic!("expected a Dest GoTo, got {other:?}"),
    }
}

#[test]
fn link_actions_resolve_string_destinations_and_indirect_uris() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Dests << /Start [3 0 R /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A 6 0 R >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 20 20 40] /A 7 0 R >>",
        "<< /S /GoTo /D (Start) >>",
        "<< /S /URI /URI 8 0 R >>",
        "(https://example.org/indirect)",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.links_on(&page).expect("links");
    assert_eq!(links.len(), 2);
    match &links[0].action {
        pdf2::LinkAction::GoTo(destination) => {
            assert_eq!(destination.page, Some(0));
            assert_eq!(destination.kind, pdf2::DestinationKind::Fit);
        }
        other => panic!("expected a named GoTo destination, got {other:?}"),
    }
    match &links[1].action {
        pdf2::LinkAction::Uri(uri) => assert_eq!(uri, "https://example.org/indirect"),
        other => panic!("expected an indirect URI string, got {other:?}"),
    }
}

/// A structure tree whose `/K` points back at itself recurses through the
/// object cache forever (the cache stops a re-*parse*, not the descent); the
/// depth bound refuses it instead of overflowing the stack.
#[test]
fn a_cyclic_structure_tree_is_refused_not_overflowed() {
    // Object 1 is the catalog; object 2 is the `/StructTreeRoot` whose `/K`
    // names object 2 again. Before the fix `read_struct_node` descended
    // 2 -> 2 -> 2 … until the stack overflowed.
    let bytes = pdf_with_trailer(
        &[
            "<< /Type /Catalog /Pages 3 0 R /StructTreeRoot 2 0 R >>",
            "<< /S /Document /K [2 0 R] >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ],
        "/Root 1 0 R",
    );
    let document = Document::open(bytes).expect("opens");
    let error = document
        .structure_tree()
        .expect_err("a cyclic tree is refused");
    assert!(error.to_string().contains("nested too deeply"), "{error}");
}

#[test]
fn info_dictionary_fields_are_read_and_absent_when_missing() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Title (A \\(test\\)) /Author (Ada) /CreationDate (D:20261215103000Z) /Producer 5 0 R >>",
        "(pdf2)",
    ];
    let document =
        Document::open(pdf_with_trailer(&objects, "/Root 1 0 R /Info 4 0 R")).expect("opens");
    let info = document.info_fields().expect("info").expect("present");
    assert_eq!(info.title.as_deref(), Some("A (test)"));
    assert_eq!(info.author.as_deref(), Some("Ada"));
    assert_eq!(info.producer.as_deref(), Some("pdf2"));
    assert_eq!(info.creation_date.as_deref(), Some("D:20261215103000Z"));
    assert_eq!(info.subject, None);
    assert_eq!(info.modification_date, None);

    let plain = Document::open(pdf_with_trailer(&objects[..3], "/Root 1 0 R")).expect("opens");
    assert_eq!(plain.info_fields().expect("info"), None);
}

#[test]
fn associated_files_read_catalog_and_page_arrays_and_decode_data() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AF [4 0 R] >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /AF [6 0 R] >>",
        "<< /Type /Filespec /UF (catalog.xml) /Desc (catalog data) /AFRelationship /Data /EF << /F 5 0 R >> >>",
        "<< /Length 5 >>\nstream\nhello\nendstream",
        "<< /Type /Filespec /F (page.bin) /AFRelationship /Source /EF << /F 7 0 R >> >>",
        "<< /Length 5 >>\nstream\nworld\nendstream",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let files = document.associated_files().expect("associated files");
    assert_eq!(files.len(), 2);
    let (page, catalog_file) = &files[0];
    assert_eq!(*page, None);
    assert_eq!(catalog_file.filename.as_deref(), Some("catalog.xml"));
    assert_eq!(catalog_file.description.as_deref(), Some("catalog data"));
    assert_eq!(catalog_file.relationship.as_deref(), Some("Data"));
    assert_eq!(
        document
            .associated_file_data(catalog_file)
            .expect("catalog data"),
        b"hello"
    );
    let (page, page_file) = &files[1];
    assert_eq!(*page, Some(0));
    assert_eq!(page_file.filename.as_deref(), Some("page.bin"));
    assert_eq!(page_file.relationship.as_deref(), Some("Source"));
    assert_eq!(
        document.associated_file_data(page_file).expect("page data"),
        b"world"
    );
    let plain_objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let plain = Document::open(pdf_with_trailer(&plain_objects, "/Root 1 0 R")).expect("opens");
    assert!(plain.associated_files().expect("files").is_empty());
}

#[test]
fn output_intents_read_fields_and_destination_profile() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /OutputIntents [4 0 R] >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (FOGRA39) /Info (Coated FOGRA39) /RegistryName (http://www.color.org) /DestOutputProfile 5 0 R >>",
        "<< /Length 3 >>\nstream\nICC\nendstream",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let intents = document.output_intents().expect("intents");
    assert_eq!(intents.len(), 1);
    let intent = &intents[0];
    assert_eq!(intent.subtype, "GTS_PDFA1");
    assert_eq!(
        intent.output_condition_identifier.as_deref(),
        Some("FOGRA39")
    );
    assert_eq!(intent.info.as_deref(), Some("Coated FOGRA39"));
    assert_eq!(
        intent.registry_name.as_deref(),
        Some("http://www.color.org")
    );
    assert_eq!(
        document.output_intent_profile(intent).expect("profile"),
        Some(b"ICC".to_vec())
    );
    let plain_objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let plain = Document::open(pdf_with_trailer(&plain_objects, "/Root 1 0 R")).expect("opens");
    assert!(plain.output_intents().expect("intents").is_empty());
}

#[test]
fn viewer_preferences_read_flags_and_name_modes() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideToolbar true /FitWindow true /Direction /R /PrintScaling /None /Duplex /DuplexFlipLongEdge /NonFullScreenPageMode /UseOutlines /DisplayDocTitle 1 >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let prefs = document
        .viewer_preferences()
        .expect("preferences")
        .expect("present");
    assert!(prefs.hide_toolbar);
    assert!(!prefs.hide_menubar);
    assert!(prefs.fit_window);
    assert!(prefs.direction_right_to_left);
    assert!(prefs.print_scaling_none);
    assert_eq!(prefs.duplex.as_deref(), Some("DuplexFlipLongEdge"));
    assert_eq!(
        prefs.non_full_screen_page_mode.as_deref(),
        Some("UseOutlines")
    );
    assert!(
        !prefs.display_doc_title,
        "non-boolean DisplayDocTitle is false"
    );
    let plain_objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let plain = Document::open(pdf_with_trailer(&plain_objects, "/Root 1 0 R")).expect("opens");
    assert_eq!(plain.viewer_preferences().expect("preferences"), None);
}

#[test]
fn annotations_list_subtypes_rects_contents_and_flags() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 10 50 30] /Contents (go) >>",
        "<< /Type /Annot /Subtype /Text /Rect [5 5 20 20] /Contents (note) /F 4 >>",
        "<< /Type /Annot /Rect [0 0 1 1] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let all = document.annotations().expect("annotations");
    assert_eq!(all.len(), 2, "annotation without /Subtype is skipped");
    let (page, link) = &all[0];
    assert_eq!(*page, 0);
    assert_eq!(link.subtype, "Link");
    assert_eq!(link.contents.as_deref(), Some("go"));
    assert_eq!(link.flags, 0);
    assert_eq!(link.rect.x0, 10.0);
    assert_eq!(link.rect.y1, 30.0);
    let (_, note) = &all[1];
    assert_eq!(note.subtype, "Text");
    assert_eq!(note.contents.as_deref(), Some("note"));
    assert_eq!(note.flags, 4, "hidden flag carried through");
    let pages = document.pages().expect("pages");
    assert_eq!(
        document.annotations_on(&pages[0]).expect("on page").len(),
        2
    );
}

#[test]
fn requirements_read_the_catalog_array() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Requirements [ << /Type /Requirement /S /PDFA /V (1) /Info (Archive) >> << /Type /Requirement /S /Other /V (2) >> ] >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let entries = document.requirements().expect("requirements");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].requirement_type.as_deref(), Some("Requirement"));
    assert_eq!(entries[0].subtype, "PDFA");
    assert_eq!(entries[0].version.as_deref(), Some("1"));
    assert_eq!(entries[0].info.as_deref(), Some("Archive"));
    assert_eq!(entries[1].subtype, "Other");
    assert_eq!(entries[1].info, None);
    let absent = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let absent = Document::open(pdf_with_trailer(&absent, "/Root 1 0 R")).expect("opens");
    assert!(absent.requirements().expect("requirements").is_empty());
}

#[test]
fn document_parts_read_the_d_part_root_tree() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /DPartRoot 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /DPartRootNode 5 0 R >>",
        "<< /Type /DPart /DParts [6 0 R 7 0 R] >>",
        "<< /Type /DPart /Parent 5 0 R >>",
        "<< /Type /DPart /Parent 5 0 R >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let parts = document.document_parts().expect("parts");
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].id, Some(ObjectId::new(5, 0)));
    assert_eq!(parts[0].parent, None);
    assert_eq!(
        parts[0].children,
        vec![ObjectId::new(6, 0), ObjectId::new(7, 0)]
    );
    assert_eq!(parts[1].parent, Some(ObjectId::new(5, 0)));
    assert_eq!(parts[2].parent, Some(ObjectId::new(5, 0)));
    let absent = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let absent = Document::open(pdf_with_trailer(&absent, "/Root 1 0 R")).expect("opens");
    assert!(absent.document_parts().expect("parts").is_empty());
}

#[test]
fn page_piece_info_reads_application_entries() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PieceInfo << /MyApp << /LastModified (D:20261216120000Z) /Private << /X 1 >> >> >> >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let pieces = document.page_piece_info(0).expect("piece info");
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].application, "MyApp");
    assert_eq!(
        pieces[0]
            .last_modified
            .as_ref()
            .map(pdf2::PdfDate::format)
            .as_deref(),
        Some("D:20261216120000Z")
    );
    assert_eq!(pieces[0].private_type.as_deref(), Some("dictionary"));
    let plain = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let plain = Document::open(pdf_with_trailer(&plain, "/Root 1 0 R")).expect("opens");
    assert!(plain.page_piece_info(0).expect("piece info").is_empty());
}

#[test]
fn annotations_resolve_indirect_subtype_rect_contents_and_flags() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype 5 0 R /Rect 6 0 R /Contents 7 0 R /F 8 0 R >>",
        "/Text",
        "[1 2 3 4]",
        "(indirect)",
        "4",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let annotation = &document.annotations().expect("annotations")[0].1;
    assert_eq!(annotation.subtype, "Text");
    assert_eq!(annotation.rect.x0, 1.0);
    assert_eq!(annotation.rect.y1, 4.0);
    assert_eq!(annotation.contents.as_deref(), Some("indirect"));
    assert_eq!(annotation.flags, 4);
}

#[test]
fn directory_readers_refuse_more_than_4096_entries() {
    use std::fmt::Write as _;
    let open_catalog = |catalog: String| {
        let objects = [
            catalog.as_str(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ];
        Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens")
    };
    let open_page = |page: String| {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            page.as_str(),
        ];
        Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens")
    };
    let requirements = "<< /Type /Requirement /S /X >>";
    let mut list = String::from("[");
    for _ in 0..4097 {
        list.push_str(requirements);
    }
    list.push(']');
    let mut catalog = String::from("<< /Type /Catalog /Pages 2 0 R /Requirements ");
    catalog.push_str(&list);
    catalog.push_str(" >>");
    let document = open_catalog(catalog);
    assert!(matches!(
        document.requirements(),
        Err(Error::TooMany { .. })
    ));

    let mut extensions = String::from("<< /Type /Catalog /Pages 2 0 R /Extensions << ");
    for index in 0..4097 {
        let _ = write!(extensions, "/K{index} << >> ");
    }
    extensions.push_str(">> >>");
    let document = open_catalog(extensions);
    assert!(matches!(document.extensions(), Err(Error::TooMany { .. })));

    let mut page =
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PieceInfo << ");
    for index in 0..4097 {
        let _ = write!(page, "/K{index} << >> ");
    }
    page.push_str(">> >>");
    let document = open_page(page);
    assert!(matches!(
        document.page_piece_info(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn measurements_read_page_and_annotation_measures() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
        /Measure << /Type /Measure /Subtype /RL /R (1 in = 1 ft) >> \
        /Annots [4 0 R] >>";
    let annot = "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
        /Measure 5 0 R >>";
    let direct = "<< /Type /Measure /Subtype /RL /R (1 cm = 1 m) >>";
    let document = open_page_with(page, annot, direct);
    let measures = document.measurements(0).expect("measures");
    assert_eq!(measures.len(), 2);
    assert_eq!(measures[0].subtype, "RL");
    assert_eq!(measures[0].scale_ratio.as_deref(), Some("1 in = 1 ft"));
    assert_eq!(measures[1].scale_ratio.as_deref(), Some("1 cm = 1 m"));
}

fn open_page_with(page: &str, annot: &str, measure: &str) -> Document {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        page,
        annot,
        measure,
    ];
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-2.0\n");
    for (index, body) in objects.iter().enumerate() {
        let _ = write!(pdf, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    pdf.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for _ in objects {
        pdf.extend_from_slice(b"0000000000 00000 n \n");
    }
    pdf.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n0\n%%EOF\n");
    Document::open(pdf).expect("opens")
}

#[test]
fn geospatial_measure_reads_polygon_systems_and_points() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
            /Measure << /Type /Measure /Subtype /GEO \
              /Bounds [0 0 0 1 1 1 1 0] \
              /GCS << /Type /GEOGCS /EPSG 4326 >> \
              /DCS << /Type /PROJCS /WKT (PROJCS[\"WGS 84\"]) >> \
              /PDU [/M /SQM /DEG] \
              /GPTS [51.5 -0.12 48.85 2.35] /LPTS [0 0 1 1] \
              /PCSM [1 0 0 0 1 0 0 0 1 0 0 0] >> >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let geo = document.geospatial(0).expect("geospatial").expect("GEO");
    assert_eq!(geo.gcs.epsg, Some(4326));
    assert_eq!(
        geo.dcs.as_ref().and_then(|d| d.kind.as_deref()),
        Some("PROJCS")
    );
    assert_eq!(geo.pdu, ["M", "SQM", "DEG"]);
    assert_eq!(geo.gpts, [51.5, -0.12, 48.85, 2.35]);
    assert_eq!(geo.lpts, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(geo.pcsm.as_ref().map(Vec::len), Some(12));

    let plain = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let plain = Document::open(pdf_with_trailer(&plain, "/Root 1 0 R")).expect("opens");
    assert!(plain.geospatial(0).expect("geospatial").is_none());

    let bad = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] \
            /Measure << /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS /EPSG 4326 >> \
            /GPTS [1 2] /PCSM [1 2 3] >> >>",
    ];
    let bad = Document::open(pdf_with_trailer(&bad, "/Root 1 0 R")).expect("opens");
    assert!(matches!(bad.geospatial(0), Err(Error::Malformed { .. })));
}

#[test]
fn fragment_destinations_resolve_page_and_named() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Dests << /intro [4 0 R /Fit] /start [3 0 R /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    ];
    let uri = "https://example.test/doc.pdf";
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    assert_eq!(document.fragment_destination(uri).expect("none"), None);
    let page = document
        .fragment_destination("doc.pdf#page=2")
        .expect("page")
        .expect("found");
    assert_eq!(page.page, Some(1));
    let named = document
        .fragment_destination("doc.pdf#nameddest=in%74ro")
        .expect("named")
        .expect("found");
    assert_eq!(named.page, Some(1));
    assert!(
        document
            .fragment_destination("doc.pdf#page=0")
            .expect("zero")
            .is_none()
    );
    assert!(
        document
            .fragment_destination("doc.pdf#page=9")
            .expect("range")
            .is_none()
    );
    assert!(
        document
            .fragment_destination("doc.pdf#missing")
            .expect("missing")
            .is_none()
    );
}

#[test]
fn page_transparency_detects_alpha_soft_masks_and_groups() {
    let open = |name: &str| {
        Document::open(std::fs::read(format!("tests/fixtures/{name}")).expect("fixture"))
            .expect("opens")
    };
    assert!(open("alpha.pdf").page_uses_transparency(0).expect("alpha"));
    assert!(
        open("soft-mask.pdf")
            .page_uses_transparency(0)
            .expect("mask")
    );
    assert!(
        !open("blank-page.pdf")
            .page_uses_transparency(0)
            .expect("blank")
    );

    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group << /S /Transparency >> >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    assert!(document.page_uses_transparency(0).expect("group"));
}

#[test]
fn annotation_lists_are_capped_at_4096_entries() {
    let mut page = String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [");
    for _ in 0..4097 {
        page.push_str("4 0 R ");
    }
    page.push_str("] >>");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        page.as_str(),
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let page = document.page(0).expect("page");
    assert!(matches!(
        document.links_on(&page),
        Err(Error::TooMany { .. })
    ));
    assert!(matches!(
        document.annotations_on(&page),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn transparency_resource_lists_are_capped_at_4096_entries() {
    use std::fmt::Write as _;
    let mut states = String::from(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /ExtGState << ",
    );
    for index in 0..4097 {
        let _ = write!(states, "/K{index} << >> ");
    }
    states.push_str(">> >> >>");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        states.as_str(),
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    assert!(matches!(
        document.page_uses_transparency(0),
        Err(Error::TooMany { .. })
    ));
}
