//! Shared `/PageLabels` validation and number-tree building (§12.4.2) for the
//! incremental editor and the new-document writer.

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::labels::PageLabelRange;
use crate::object::{Dictionary, Object, PdfString};

/// Validate `ranges` against a document with `pages` pages and build the
/// `/PageLabels` dictionary, its `/Nums` array sorted by start index.
pub(crate) fn page_labels_tree(pages: usize, ranges: &[PageLabelRange]) -> Result<Dictionary> {
    if ranges.is_empty() {
        return Err(Error::malformed("/PageLabels needs at least one range"));
    }
    if ranges.len() > 4096 {
        return Err(Error::TooMany {
            what: "/PageLabels ranges",
            limit: 4096,
        });
    }
    let mut sorted = ranges.to_vec();
    sorted.sort_by_key(|range| range.start);
    for (index, range) in sorted.iter().enumerate() {
        if range.start >= pages {
            return Err(Error::malformed(
                "a page label range starts past the last page",
            ));
        }
        if index > 0 && sorted[index - 1].start == range.start {
            return Err(Error::malformed("page label ranges need unique starts"));
        }
        if range.first < 1 {
            return Err(Error::malformed("a page label /St must be positive"));
        }
        if range
            .prefix
            .as_deref()
            .is_some_and(|prefix| prefix.len() > crate::labels::MAX_LABEL_PREFIX_BYTES)
        {
            return Err(Error::TooMany {
                what: "a page label /P prefix",
                limit: crate::labels::MAX_LABEL_PREFIX_BYTES,
            });
        }
        if let Some(style) = &range.style
            && !matches!(style.as_str(), "D" | "R" | "r" | "A" | "a")
        {
            return Err(Error::malformed("unknown page label style"));
        }
    }
    let mut nums = Vec::with_capacity(sorted.len() * 2);
    for range in sorted {
        nums.push(Object::Integer(range.start as i64));
        let mut dict = Dictionary::new();
        if let Some(style) = range.style {
            dict.insert("S", Object::name(style));
        }
        if let Some(prefix) = range.prefix {
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(&prefix);
            dict.insert("P", Object::String(string));
        }
        if range.first != 1 {
            dict.insert("St", Object::Integer(range.first));
        }
        nums.push(Object::Dictionary(dict));
    }
    let mut tree = Dictionary::new();
    tree.insert("Nums", Object::Array(nums));
    Ok(tree)
}

#[cfg(test)]
mod tests {
    use crate::{Document, MutableDocument, PageLabelRange};

    fn document() -> Document {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ];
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
        Document::open(out).expect("opens")
    }

    #[test]
    fn page_label_ranges_are_capped() {
        let mut edit = MutableDocument::new(document());
        let ranges = vec![
            PageLabelRange {
                start: 0,
                style: Some("D".to_owned()),
                prefix: None,
                first: 1,
            };
            4097
        ];
        assert!(matches!(
            edit.set_page_labels(&ranges),
            Err(crate::Error::TooMany { limit: 4096, .. })
        ));
    }

    #[test]
    fn oversized_page_label_prefix_is_refused() {
        let mut edit = MutableDocument::new(document());
        let range = PageLabelRange {
            start: 0,
            style: None,
            prefix: Some("x".repeat(4097)),
            first: 1,
        };
        assert!(matches!(
            edit.set_page_labels(&[range]),
            Err(crate::Error::TooMany { limit: 4096, .. })
        ));
    }
}
