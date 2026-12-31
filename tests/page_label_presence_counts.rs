fn pdf(objects: &[&str]) -> Vec<u8> {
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

fn pages(count: usize) -> Vec<String> {
    let kids: Vec<String> = (0..count)
        .map(|index| format!("{} 0 R", index + 3))
        .collect();
    let mut objects = vec![format!(
        "<< /Type /Pages /Kids [{}] /Count {count} >>",
        kids.join(" ")
    )];
    objects.extend(
        (0..count).map(|_| "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned()),
    );
    objects
}

fn document(catalog: &str, page_count: usize) -> pdf2::Document {
    let page_objects = pages(page_count);
    let mut objects: Vec<String> = Vec::new();
    objects.push(catalog.to_owned());
    for object in &page_objects {
        objects.push(object.clone());
    }
    let refs: Vec<&str> = objects.iter().map(String::as_str).collect();
    pdf2::Document::open(pdf(&refs)).expect("opens")
}

fn assert_parity(document: &pdf2::Document) {
    let labels = document.page_labels().expect("labels");
    let expected = labels.iter().filter(|label| !label.is_empty()).count();
    assert_eq!(document.page_label_count().expect("count"), expected);
    assert_eq!(document.has_page_labels().expect("presence"), expected > 0);
}

#[test]
fn presence_matches_computed_labels_for_empty_and_styled_rules() {
    let absent = document("<< /Type /Catalog /Pages 2 0 R >>", 2);
    assert!(absent.page_labels().expect("labels").is_empty());
    assert_parity(&absent);

    let empty = document(
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << >>] >> >>",
        2,
    );
    assert_eq!(empty.page_labels().expect("labels"), ["", ""]);
    assert_parity(&empty);
    assert!(!empty.has_page_labels().expect("presence"));
    assert_eq!(empty.page_label_count().expect("count"), 0);

    let prefix_only = document(
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /P (Cover) >>] >> >>",
        2,
    );
    assert_eq!(
        prefix_only.page_labels().expect("labels"),
        ["Cover", "Cover"]
    );
    assert_parity(&prefix_only);

    let styled = document(
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /a /St 27 >>] >> >>",
        2,
    );
    assert_eq!(styled.page_labels().expect("labels"), ["aa", "bb"]);
    assert_parity(&styled);
}

#[test]
fn presence_matches_computed_labels_for_ranges_and_gaps() {
    let ranged = document(
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [1 << /S /R /St 3 >> 3 << /P (App-) >> 4 << >>] >> >>",
        6,
    );
    assert_eq!(
        ranged.page_labels().expect("labels"),
        ["", "III", "IV", "App-", "", ""]
    );
    assert_parity(&ranged);
    assert_eq!(ranged.page_label_count().expect("count"), 3);

    let past_end = document(
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [5 << /S /D >>] >> >>",
        2,
    );
    assert_eq!(past_end.page_labels().expect("labels"), ["", ""]);
    assert_parity(&past_end);

    let duplicate_start = document(
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [1 << /P (A) >> 1 << >>] >> >>",
        2,
    );
    assert_eq!(duplicate_start.page_labels().expect("labels"), ["", ""]);
    assert_parity(&duplicate_start);
}

#[test]
fn presence_propagates_malformed_first_values_like_page_labels() {
    for first in ["0", "-1"] {
        let catalog = format!(
            "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /D /St {first} >>] >> >>"
        );
        let document = document(&catalog, 2);
        assert!(matches!(
            document.page_labels(),
            Err(pdf2::Error::Malformed { .. })
        ));
        assert!(matches!(
            document.has_page_labels(),
            Err(pdf2::Error::Malformed { .. })
        ));
        assert!(matches!(
            document.page_label_count(),
            Err(pdf2::Error::Malformed { .. })
        ));
    }
}
