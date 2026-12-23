//! PDF/A trailing-data clause (ISO 19005-1/2/3 §6.1.3, rule 6.1.3-3).
//!
//! No data shall follow the last end-of-file (`%%EOF`) marker except a single
//! optional end-of-line marker. PDF/A-4 carries the same rule under its own
//! `pdfa4-after-eof` finding, so this check covers parts 1, 2 and 3.

use pdf2::Document;

use crate::validate::Finding;

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        _ => "PDF/A-3",
    }
}

/// The byte offset of the last `%%EOF` in `data`, or `None` when absent.
fn find_last_eof(data: &[u8]) -> Option<usize> {
    data.windows(b"%%EOF".len())
        .rposition(|window| window == b"%%EOF")
}

/// Whether `trailing` is empty or a single end-of-line marker.
fn single_eol(trailing: &[u8]) -> bool {
    matches!(trailing, b"" | b"\n" | b"\r" | b"\r\n")
}

/// Run the trailing-data clause for PDF/A-1/2/3.
pub(crate) fn trailing_data_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"4" {
        return Vec::new();
    }
    let data = document.base_bytes();
    let Some(eof) = find_last_eof(data) else {
        // A missing `%%EOF` is a structural failure the parser already
        // reports; this clause is about what follows the marker.
        return Vec::new();
    };
    let trailing = &data[eof + b"%%EOF".len()..];
    if single_eol(trailing) {
        return Vec::new();
    }
    vec![Finding {
        check: "pdfa-trailing-data",
        clause: "6.1.3",
        detail: format!(
            "data follows the last %%EOF marker; {} allows at most a single EOL marker after it",
            label(part)
        ),
    }]
}
