use pdf2::Document;

fn pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /Dests 4 0 R >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Names [(Intro) [3 0 R /Fit] (A&B) [3 0 R /Fit]] >>".to_owned(),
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
    out
}

#[test]
fn named_destination_parameters_search_only_the_first_value() {
    let document = Document::open(pdf()).expect("opens");
    for uri in [
        "doc.pdf#nameddest=Intro&zoom=100",
        "doc.pdf#dest=Intro&view=Fit",
        "doc.pdf#Intro&zoom=100",
        "doc.pdf#nameddest=Intro&zoom=100,0,0",
    ] {
        let destination = document
            .fragment_destination(uri)
            .expect(uri)
            .unwrap_or_else(|| panic!("{uri} should resolve"));
        assert_eq!(destination.page, Some(0), "{uri}");
    }
    let encoded = document
        .fragment_destination("doc.pdf#nameddest=A%26B&zoom=100")
        .expect("percent")
        .expect("A&B resolves");
    assert_eq!(encoded.page, Some(0));
    let encoded_bare = document
        .fragment_destination("doc.pdf#A%26B")
        .expect("percent bare")
        .expect("A&B resolves");
    assert_eq!(encoded_bare.page, Some(0));
    assert!(
        document
            .fragment_destination("doc.pdf#nameddest=A&B")
            .expect("split before decode")
            .is_none()
    );
}

#[test]
fn page_and_parameter_only_fragments_keep_their_behavior() {
    let document = Document::open(pdf()).expect("opens");
    let page = document
        .fragment_destination("doc.pdf#page=1&zoom=100")
        .expect("page")
        .expect("found");
    assert_eq!(page.page, Some(0));
    assert!(
        document
            .fragment_destination("doc.pdf#page=0")
            .expect("zero")
            .is_none()
    );
    assert!(
        document
            .fragment_destination("doc.pdf#page=2")
            .expect("range")
            .is_none()
    );
    for uri in [
        "doc.pdf#zoom=100",
        "doc.pdf#view=Fit",
        "doc.pdf#nameddest=Missing&zoom=100",
        "doc.pdf#",
        "doc.pdf",
    ] {
        assert!(
            document.fragment_destination(uri).expect(uri).is_none(),
            "{uri}"
        );
    }
}
