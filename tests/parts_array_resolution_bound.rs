//! Document-part readers refuse direct arrays without resolving their entries
//! first.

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

fn catalog(extra: &str) -> Document {
    Document::open(pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R {extra} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

#[test]
fn dpart_root_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/DPartRoot [99 0 R]");
    let error = document.document_parts().expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "/DPartRoot must be a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn dpart_root_node_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/DPartRoot << /DPartRootNode [99 0 R] >>");
    let error = document.document_parts().expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "a /DPart must be a dictionary"
        ),
        "{error:?}"
    );
}

#[test]
fn dpart_child_direct_array_is_refused_without_resolving_entries() {
    let document = catalog("/DPartRoot << /DPartRootNode << /DParts [[99 0 R]] >> >>");
    let error = document.document_parts().expect_err("not a dictionary");
    assert!(
        matches!(
            error,
            Error::Malformed { what, .. } if what == "a /DPart must be a dictionary"
        ),
        "{error:?}"
    );
}
