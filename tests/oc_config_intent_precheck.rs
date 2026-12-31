//! Optional content configuration `/Intent` bounds checked on a direct array
//! (§8.11.4.3, Table 99).

use pdf2::{Document, Error, OptionalContentConfigurationIntent};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

fn with_default_intent(intent_entry: &str) -> Vec<u8> {
    build_pdf(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /D << /BaseState /ON /Intent {intent_entry} >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

#[test]
fn direct_intent_array_over_cap_is_refused() {
    let over_cap = std::iter::repeat_n("/View", 4097)
        .collect::<Vec<_>>()
        .join(" ");
    let pdf = with_default_intent(&format!("[{over_cap}]"));
    let doc = Document::open(&pdf[..]).expect("opens");
    let err = doc
        .optional_content_default_intent()
        .expect_err("over-cap array is refused");
    assert!(
        matches!(
            err,
            Error::TooMany {
                what: "an optional content configuration /Intent array entries",
                limit: 4096,
            }
        ),
        "{err:?}"
    );
}

#[test]
fn direct_intent_arrays_within_cap_are_read() {
    let at_cap = std::iter::repeat_n("/All", 4096)
        .collect::<Vec<_>>()
        .join(" ");
    let pdf = with_default_intent(&format!("[{at_cap}]"));
    let doc = Document::open(&pdf[..]).expect("opens");
    let read = doc.optional_content_default_intent().expect("at-cap array");
    assert_eq!(read.names.len(), 4096);
    assert!(read.names.iter().all(|name| name == "All"));

    let pdf = with_default_intent("[/View /Design]");
    let doc = Document::open(&pdf[..]).expect("opens");
    assert_eq!(
        doc.optional_content_default_intent().expect("valid array"),
        OptionalContentConfigurationIntent {
            names: vec!["View".into(), "Design".into()],
        }
    );
}
