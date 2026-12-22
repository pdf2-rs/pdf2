use super::*;

fn document(lang: &str) -> Document {
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R /Lang ({lang}) >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
    ];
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
    Document::open(out).expect("opens")
}

#[test]
fn oversized_catalog_string_is_refused() {
    let document = document(&"x".repeat(MAX_CATALOG_VALUE_BYTES + 1));
    assert!(matches!(
        document.document_language(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}

#[test]
fn oversized_viewer_preference_name_is_refused() {
    let name = "A".repeat(MAX_CATALOG_VALUE_BYTES + 1);
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /Duplex /{name} >> >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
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
    let document = Document::open(out).expect("opens");
    assert!(matches!(
        document.viewer_preferences(),
        Err(Error::TooMany { limit: 4096, .. })
    ));
}
