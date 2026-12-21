use pdf2::{Document, Error, MutableDocument};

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

#[test]
fn shared_name_tree_children_cannot_blow_up_the_walk() {
    // Sixteen levels of `Kids [next next]` reference the same node twice, so a
    // walk without a total node budget expands to 2^17 - 1 visits while the
    // file itself stays tiny.
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 3 0 R >> >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
    ];
    for number in 3..19 {
        objects.push(format!(
            "<< /Kids [{} 0 R {} 0 R] >>",
            number + 1,
            number + 1
        ));
    }
    objects.push("<< /Kids [] >>".to_owned());

    let document = Document::open(pdf(&objects)).expect("opens");
    let mut edit = MutableDocument::new(document);
    let result = edit.attach_file("note.txt", b"hi", None);
    assert!(
        matches!(
            result,
            Err(Error::TooMany {
                what: "an /EmbeddedFiles name tree's nodes",
                limit: 65_536,
            })
        ),
        "{result:?}"
    );
}
