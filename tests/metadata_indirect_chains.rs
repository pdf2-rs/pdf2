use pdf2::Document;

fn pdf(objects: &[&str]) -> Vec<u8> {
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
fn metadata_follows_indirect_reference_chains_and_refuses_cycles() {
    let packet = concat!(
        "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>",
        "<rdf:Description xmlns:dc='http://purl.org/dc/elements/1.1/'>",
        "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Chained Title</rdf:li></rdf:Alt></dc:title>",
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    let stream = format!(
        "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{}\nendstream",
        packet.len(),
        packet
    );
    let chained = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Metadata 4 0 R >>",
        "5 0 R",
        stream.as_str(),
    ]))
    .expect("opens");
    assert!(chained.has_metadata().expect("catalog presence"));
    assert_eq!(
        chained.metadata().expect("catalog packet"),
        Some(packet.as_bytes().to_vec())
    );
    assert_eq!(
        chained
            .metadata_fields()
            .expect("catalog fields")
            .and_then(|fields| fields.title),
        Some("Chained Title".to_owned())
    );
    assert_eq!(
        chained.page_metadata(0).expect("page packet"),
        Some(packet.as_bytes().to_vec())
    );
    assert_eq!(
        chained
            .page_metadata_fields(0)
            .expect("page fields")
            .and_then(|fields| fields.title),
        Some("Chained Title".to_owned())
    );

    let null_chain = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Metadata 4 0 R >>",
        "5 0 R",
        "null",
    ]))
    .expect("opens");
    assert_eq!(null_chain.metadata().expect("catalog null chain"), None);
    assert!(!null_chain.has_metadata().expect("catalog null presence"));
    assert_eq!(null_chain.page_metadata(0).expect("page null chain"), None);

    let cyclic = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Metadata 4 0 R >>",
        "5 0 R",
        "4 0 R",
    ]))
    .expect("opens");
    for result in [
        cyclic.metadata().map(|_| ()),
        cyclic.metadata_fields().map(|_| ()),
        cyclic.has_metadata().map(|_| ()),
        cyclic.page_metadata(0).map(|_| ()),
        cyclic.page_metadata_fields(0).map(|_| ()),
    ] {
        let error = result.expect_err("cycle refused");
        assert!(
            matches!(error, pdf2::Error::Malformed { .. })
                && error.to_string().contains("cyclic indirect reference"),
            "{error}"
        );
    }

    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
    ];
    for number in 4..=20 {
        objects.push(format!("{} 0 R", number + 1));
    }
    objects.push(stream);
    let refs: Vec<&str> = objects.iter().map(String::as_str).collect();
    let over_deep = Document::open(pdf(&refs)).expect("opens");
    let error = over_deep.metadata().expect_err("deep chain refused");
    assert!(
        matches!(error, pdf2::Error::Malformed { .. })
            && error.to_string().contains("deeper than 16"),
        "{error}"
    );
}
