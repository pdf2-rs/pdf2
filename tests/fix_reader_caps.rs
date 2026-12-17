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
fn oversized_info_dictionary_is_refused() {
    let entries = (0..4097)
        .map(|index| format!("/K{index} 0"))
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        format!("<< {entries} >>"),
    ]);
    let out = String::from_utf8(bytes)
        .unwrap()
        .replace("/Root 1 0 R >>", "/Root 1 0 R /Info 4 0 R >>");
    let document = Document::open(out.into_bytes()).expect("opens");
    assert!(matches!(
        document.info_fields(),
        Err(Error::TooMany {
            what: "/Info entries",
            limit: 4096
        })
    ));
}

#[test]
fn oversized_nested_choice_option_array_is_refused() {
    let parts = "(x) ".repeat(4097);
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        format!("<< /T (Choice) /FT /Ch /Opt [[{parts}]] >>"),
    ]);
    let document = Document::open(bytes).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert!(matches!(
        fields[0].choices(&document),
        Err(Error::TooMany {
            what: "/Opt choice option entries",
            limit: 4096
        })
    ));
}

#[test]
fn oversized_direct_af_array_is_refused() {
    let entries = std::iter::repeat_n("4 0 R", 4097)
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /AF [{entries}] >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        "<< /UF (a) >>".to_owned(),
    ]);
    let document = Document::open(bytes).expect("opens");
    assert!(matches!(
        document.associated_files(),
        Err(Error::TooMany {
            what: "/AF entries",
            limit: 4096
        })
    ));
}
