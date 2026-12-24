//! Optional-content configuration `/ON` and `/OFF` entries share one
//! aggregate ceiling across every configuration, so a repeated indirect array
//! cannot multiply the returned lists past the bound.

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

#[test]
fn repeated_configuration_entry_arrays_share_the_aggregate_bound() {
    // 17 configurations each name the same 4096-reference /ON array:
    // 69_632 entries in total, past the 65_536-entry aggregate ceiling.
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 4 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_string(),
        "<< /OCGs [5 0 R] /Configs [6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 11 0 R 12 0 R 13 0 R \
         14 0 R 15 0 R 16 0 R 17 0 R 18 0 R 19 0 R 20 0 R 21 0 R 22 0 R] >>"
            .to_string(),
        "<< /Type /OCG /Name (Group) >>".to_string(),
    ];
    for number in 6..=22 {
        objects.push(format!(
            "<< /Name (Config {number}) /BaseState /ON /ON 23 0 R >>"
        ));
    }
    let entries = "5 0 R ".repeat(4096);
    objects.push(format!("[{entries}]"));

    let document = Document::open(pdf(&objects)).expect("opens");
    let error = document
        .optional_content_configurations()
        .expect_err("aggregate configuration entries must be refused");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "optional content configuration entries",
                limit: 65_536
            }
        ),
        "{error:?}"
    );
}
