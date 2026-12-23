//! The decoded-bytes budget: a stream that would expand past it is refused
//! instead of allocated.
//!
//! Without the cap a 1 MiB file expands to a gigabyte — measured at 0.43 s into
//! 1 073 741 824 bytes — which in a browser tab is a denial of service rather
//! than a rendering failure (`docs/RENDERING-QUALITY.md`). The bomb here is
//! built at test time, never committed: `tests/fixtures` is the benchmark's
//! input set, so a gigabyte-inflating fixture would make `cargo gate --full`
//! inflate a gigabyte on every run.

use pdf2::filter::DEFAULT_DECODE_LIMIT;
use pdf2::{Document, Error};
use std::assert_matches;

/// A committed fixture, read as bytes.
fn read(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// A one-page PDF whose content stream is `payload`, Flate-encoded.
fn pdf_with_flate_stream(payload: &[u8]) -> Vec<u8> {
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(payload, 1);
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: Vec<usize> = Vec::new();
    let mut object = |number: usize, body: &[u8], out: &mut Vec<u8>| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(1, b"<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>",
        &mut out,
    );
    offsets.push(out.len());
    out.extend_from_slice(b"4 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            compressed.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&compressed);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn content_of(document: &Document) -> pdf2::Result<Vec<u8>> {
    let page = document.page(0).expect("page");
    document.page_content(&page)
}

#[test]
fn the_default_budget_is_a_quarter_of_a_gigabyte() {
    let document = Document::open(pdf_with_flate_stream(b"BT ET")).expect("open");
    assert_eq!(document.decoded_limit(), 256 << 20);
    assert_eq!(document.decoded_limit(), DEFAULT_DECODE_LIMIT);
}

#[test]
fn a_stream_past_the_budget_is_refused_rather_than_allocated() {
    // 16 MiB of zeros compress to a few kilobytes: the file size says nothing
    // about what decoding it costs.
    let bomb = pdf_with_flate_stream(&vec![0_u8; 16 << 20]);
    assert!(
        bomb.len() < 256 * 1024,
        "the bomb file is small: {}",
        bomb.len()
    );
    let document = Document::open(bomb).expect("open");
    document.set_decoded_limit(1 << 20);
    let started = std::time::Instant::now();
    let error = content_of(&document).expect_err("past the budget");
    assert_matches!(error, Error::Limit { limit, .. } if limit == 1 << 20, "{error}");
    assert!(
        error.to_string().contains("1048576"),
        "names the budget: {error}"
    );
    assert!(
        started.elapsed().as_secs_f64() < 5.0,
        "refused in bounded time: {:?}",
        started.elapsed()
    );
}

#[test]
fn the_setter_both_raises_and_lowers() {
    let payload = vec![b'x'; 4 << 20];
    let document = Document::open(pdf_with_flate_stream(&payload)).expect("open");
    document.set_decoded_limit(1 << 20);
    assert!(content_of(&document).is_err(), "1 MiB is not enough");

    document.set_decoded_limit(8 << 20);
    let content = content_of(&document).expect("8 MiB is enough");
    assert_eq!(content.len(), payload.len());

    document.set_decoded_limit(1 << 20);
    assert!(content_of(&document).is_err(), "lowering refuses it again");
}

#[test]
fn the_budget_does_not_disturb_the_committed_fixtures() {
    for fixture in ["text.pdf", "calibration.pdf", "book.pdf"] {
        let path = format!("{}/tests/fixtures/{fixture}", env!("CARGO_MANIFEST_DIR"));
        let document = Document::open_path(&path).expect("open fixture");
        assert_eq!(document.decoded_limit(), DEFAULT_DECODE_LIMIT);
        for index in 0..document.pages().expect("pages").len() {
            let page = document.page(index).expect("page");
            document.page_content(&page).expect("the fixture decodes");
        }
    }
}

/// A zlib stream that inflates to `total` bytes, built with a 1 MiB working set
/// so the test does not need the gigabyte to exist.
fn bomb_stream(total: usize) -> Vec<u8> {
    use miniz_oxide::deflate::core::{
        CompressorOxide, TDEFLFlush, TDEFLStatus, compress, create_comp_flags_from_zip_params,
    };
    let mut state = CompressorOxide::new(create_comp_flags_from_zip_params(1, 15, 0));
    let chunk = vec![0_u8; 1 << 20];
    let mut buffer = vec![0_u8; 1 << 16];
    let rounds = total / chunk.len();
    let mut out = Vec::new();
    for round in 0..rounds {
        let flush = if round + 1 == rounds {
            TDEFLFlush::Finish
        } else {
            TDEFLFlush::None
        };
        let mut input: &[u8] = &chunk;
        loop {
            let (status, consumed, written) = compress(&mut state, input, &mut buffer, flush);
            out.extend_from_slice(&buffer[..written]);
            input = &input[consumed..];
            if matches!(status, TDEFLStatus::Done) || (consumed == 0 && written == 0) {
                break;
            }
        }
    }
    out
}

#[test]
fn a_stream_past_the_default_budget_is_refused() {
    // The pre-fix measurement (F1) was a 1 043 364-byte file expanding to
    // 1 073 741 824 bytes; the cap is size-independent, so this generates
    // 320 MiB — a quarter of the way in, five times a debug-mode second cheaper
    // per gate run — and the refusal is the same code path. Never committed:
    // the compressed form is small and the expansion stops at the budget.
    let compressed = bomb_stream(320 << 20);
    assert!(
        compressed.len() < 8 * 1024 * 1024,
        "the stream compresses small: {} bytes",
        compressed.len()
    );
    let document = Document::open(b"not used").expect_err("not a document");
    assert!(document.to_string().contains("malformed"), "{document}");

    let started = std::time::Instant::now();
    let error = pdf2::filter::decode_filter(pdf2::filter::Filter::FlateDecode, &compressed, None)
        .expect_err("past the default budget");
    let elapsed = started.elapsed();
    assert_matches!(
        error,
        Error::Limit { limit, .. } if limit == DEFAULT_DECODE_LIMIT,
        "{error}"
    );
    assert!(
        error.to_string().contains("268435456"),
        "names the budget: {error}"
    );
    assert!(
        elapsed.as_secs() < 30,
        "refused in bounded time: {elapsed:?}"
    );
}

#[test]
fn the_object_ceiling_refuses_a_document_that_asks_for_too_much() {
    // The counting is of objects *read*, so the fixture is an ordinary document
    // and the budget is what makes it refuse: a crafted cross-reference naming
    // millions costs the parse of every one of them.
    let document = Document::open(read("tests/fixtures/page-tree.pdf")).expect("open");
    document.set_object_limit(2);
    assert_eq!(document.object_limit(), 2);
    let mut seen = 0;
    let mut refused = None;
    for number in 1..=64_u32 {
        match document.get_object_by_number(number) {
            Ok(_) => seen += 1,
            Err(Error::TooMany { what, limit }) => {
                refused = Some((what, limit));
                break;
            }
            Err(_) => {}
        }
    }
    let (what, limit) = refused.expect("a third object is refused");
    assert_eq!((what, limit), ("the number of objects read", 2));
    assert_eq!(seen, 2, "exactly the budget is read");
}

/// A small PDF whose `/ObjStm` 4 declares `n` pairs and whose xref stream
/// stores object 6 at index 0 of that stream.
fn pdf_with_object_stream(n: usize, header: &str, body: &str) -> Vec<u8> {
    let row = |kind: u8, a: u32, b: u16| {
        let mut row = [0_u8; 7];
        row[0] = kind;
        row[1..5].copy_from_slice(&a.to_be_bytes());
        row[5..7].copy_from_slice(&b.to_be_bytes());
        row
    };
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    object(
        &mut out,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
    );
    let data = format!("{header}{body}");
    let objstm = format!(
        "<< /Type /ObjStm /N {n} /First {} /Length {} >>\nstream\n{data}\nendstream",
        header.len(),
        data.len()
    );
    object(&mut out, objstm.as_bytes());
    let xref_offset = out.len() as u32;
    offsets.push(out.len());
    let mut rows = Vec::with_capacity(7 * 7);
    rows.extend_from_slice(&row(0, 0, 65_535));
    for offset in &offsets {
        rows.extend_from_slice(&row(1, *offset as u32, 0));
    }
    rows.extend_from_slice(&row(2, 4, 0));
    out.extend_from_slice(b"5 0 obj\n");
    out.extend_from_slice(
        format!(
            "<< /Type /XRef /Size 7 /W [1 4 2] /Root 1 0 R /Length {} >>\nstream\n",
            rows.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&rows);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    out.extend_from_slice(format!("startxref\n{xref_offset}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn an_objstm_n_past_the_object_limit_fails_before_parsing_its_body() {
    // Eight header pairs but a body that cannot parse: the declared count is
    // refused against the budget before the body is touched.
    let pdf = pdf_with_object_stream(8, &"6 0 ".repeat(8), "<<");
    let document = Document::open(pdf).expect("open");
    document.set_object_limit(2);
    assert_matches!(
        document.get_object_by_number(6),
        Err(Error::TooMany {
            what: "the number of objects read",
            limit: 2
        })
    );

    // Four pairs all naming object 6 would keep the cache small on every
    // insert; the declared count still exceeds the budget and is refused.
    // The distinct offsets keep each entry's body slice separate.
    let pdf = pdf_with_object_stream(4, "6 0 6 3 6 6 6 9 ", "42 42 42 42");
    let document = Document::open(pdf).expect("open");
    document.set_object_limit(3);
    assert_matches!(
        document.get_object_by_number(6),
        Err(Error::TooMany {
            what: "the number of objects read",
            limit: 3
        })
    );
    document.set_object_limit(8);
    assert_eq!(
        document.get_object_by_number(6).expect("within budget"),
        pdf2::Object::Integer(42)
    );
}

#[test]
fn the_page_ceiling_refuses_a_page_tree_that_lists_too_many() {
    let document = Document::open(read("tests/fixtures/page-tree.pdf")).expect("open");
    let total = document.page_count().expect("count");
    assert!(total > 1, "the fixture has several pages");
    document.set_page_limit(total - 1);
    let error = document.pages().expect_err("one page over the ceiling");
    match error {
        Error::TooMany { what, limit } => {
            assert_eq!(what, "the page tree");
            assert_eq!(limit, total - 1);
        }
        other => panic!("wrong error: {other:?}"),
    }
    // Lifting it lets the same document through: the limit is a budget, not a
    // verdict about the file.
    document.set_page_limit(usize::MAX);
    assert_eq!(document.page_count().expect("count"), total);
}

// The fixes below each turn an attacker-chosen size into a refusal instead of
// a panic, a hang, or a gigabyte allocation. They build their input at test
// time, never committed, for the same reason as the bomb above.

/// A PNG predictor with an implausibly wide row must be refused by
/// `Predictor::from_dict` before its two row buffers are allocated. The bound
/// lives in the dictionary reader, so it is checked here directly.
#[test]
fn an_implausible_predictor_row_is_refused() {
    // columns 65535 · colors 255 · bits 255 would size two ~500 MB row buffers.
    let mut parms = pdf2::object::Dictionary::new();
    parms.insert(b"Predictor".to_vec(), pdf2::object::Object::Integer(15));
    parms.insert(b"Columns".to_vec(), pdf2::object::Object::Integer(65_535));
    parms.insert(b"Colors".to_vec(), pdf2::object::Object::Integer(255));
    parms.insert(
        b"BitsPerComponent".to_vec(),
        pdf2::object::Object::Integer(255),
    );
    let started = std::time::Instant::now();
    let error = pdf2::filter::Predictor::from_dict(Some(&parms))
        .expect_err("implausible predictor row is refused");
    assert!(
        error.to_string().contains("wider than any real image"),
        "{error}"
    );
    assert!(
        started.elapsed().as_secs_f64() < 1.0,
        "refused before allocating: {:?}",
        started.elapsed()
    );
}

/// A one-page PDF whose page carries `measure` as its `/Measure` dictionary.
fn geospatial_pdf(measure: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |number: usize, body: &str, out: &mut Vec<u8>| {
        offsets.push((number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    };
    object(1, "<< /Type /Catalog /Pages 2 0 R >>", &mut out);
    object(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>", &mut out);
    object(
        3,
        &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Measure {measure} >>"),
        &mut out,
    );
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(b"trailer\n<< /Size 4 /Root 1 0 R >>\n");
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

/// An oversized `/GPTS` or `/PDU` array must be refused before its entries are
/// resolved: resolving clones every referenced object, so a repeated reference
/// to a large object would otherwise allocate its size thousands of times
/// before the 4096-entry ceiling is checked.
#[test]
fn oversized_geospatial_arrays_are_refused_before_resolving_entries() {
    // Every reference is missing, so resolving first fails with a different
    // error; the ceiling must win instead, proving no entry was resolved.
    let missing = "999 0 R ".repeat(4097);
    let gpts =
        format!("<< /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS >> /GPTS [ {missing}] >>");
    let document = Document::open(geospatial_pdf(&gpts)).expect("open");
    assert_matches!(
        document.geospatial(0),
        Err(Error::TooMany {
            what: "geospatial array entries",
            limit: 4096
        })
    );

    let pdu = format!(
        "<< /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS >> \
         /GPTS [0 0] /PDU [ {missing}] >>"
    );
    let document = Document::open(geospatial_pdf(&pdu)).expect("open");
    assert_matches!(
        document.geospatial(0),
        Err(Error::TooMany {
            what: "geospatial /PDU entries",
            limit: 4096
        })
    );
}

/// An xref-rebuild scan over a file whose leading bytes are all digits must
/// not underflow-index the generation separator check.
#[test]
fn a_leading_digit_run_does_not_panic_the_rebuild_scan() {
    // A valid header, no usable xref, and a leading `999 obj` that drives the
    // scan's generation cursor to 0. Before the fix this indexed
    // `trimmed[cursor - 1]` with `cursor == 0` and panicked.
    let mut bytes = b"%PDF-1.7\n".to_vec();
    bytes.extend_from_slice(b"999 obj\n");
    bytes.extend_from_slice(b"trailer\n<< /Root 1 0 R /Size 1 >>\n");
    // No startxref: force the rebuild path.
    let _ = Document::open(bytes);
}
