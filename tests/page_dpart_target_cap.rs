//! Cap on entries in a page `/DPart` target dictionary (§14.12.3).

use pdf2::{Document, Error, Object};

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

fn with_dpart_entries(entries: usize) -> Vec<u8> {
    let mut dict = "<< /Type /DPart".to_owned();
    for index in 0..entries {
        dict.push_str(&format!(" /K{index} {index}"));
    }
    dict.push_str(" >>");
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /DPart 4 0 R >>".to_owned(),
        dict,
    ])
}

#[test]
fn page_dpart_target_dictionary_entry_cap() {
    for allowed in [0, 4095] {
        let document = Document::open(with_dpart_entries(allowed)).expect("opens");
        assert_eq!(
            document.page_dpart(0).expect("within cap reads"),
            Some(pdf2::ObjectId::new(4, 0)),
            "{allowed} extra entries plus /Type is within the 4096-entry cap"
        );
    }

    let document = Document::open(with_dpart_entries(4096)).expect("opens");
    let error = document
        .page_dpart(0)
        .expect_err("4097 entries exceed the cap");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "a page /DPart dictionary",
                limit: 4096
            }
        ),
        "{error:?}"
    );

    let document = Document::open(with_dpart_entries(0)).expect("opens");
    let part_id = pdf2::ObjectId::new(4, 0);
    let Object::Dictionary(dict) = document.get_object(part_id).expect("part") else {
        panic!("/DPart is a dictionary");
    };
    assert_eq!(dict.entries().len(), 1, "normal /DPart has only /Type");
    assert_eq!(dict.get(b"Type"), Some(&Object::Name(b"DPart".to_vec())));
}
