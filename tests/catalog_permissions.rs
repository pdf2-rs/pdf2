use pdf2::{Document, Error, Object, ObjectId};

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

fn open(catalog: &str, extra: &[&str]) -> Document {
    let mut objects = vec![
        catalog.to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
    ];
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    Document::open(pdf(&objects)).expect("opens")
}

fn malformed(document: &Document, expected: &str) {
    match document.catalog_permissions() {
        Err(Error::Malformed { what, .. }) => assert_eq!(what, expected),
        other => panic!("expected malformed `{expected}`, got {other:?}"),
    }
}

#[test]
fn catalog_permissions_reads_raw_direct_and_indirect_entries() {
    let document = open(
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R /UR3 5 0 R \
         /UR << /Type /Sig /Extra 1 >> /CR << /Type /Sig /Certified true >> >> >>",
        &[
            "<< /Type /Sig /Filter /Adobe.PPKLite >>",
            "<< /Type /Sig >>",
        ],
    );
    let perms = document
        .catalog_permissions()
        .expect("permissions")
        .expect("present");
    assert_eq!(perms.doc_mdp, Some(Object::Reference(ObjectId::new(4, 0))));
    assert_eq!(
        perms.usage_rights,
        Some(Object::Reference(ObjectId::new(5, 0)))
    );
    let Some(Object::Dictionary(usage_rights)) = &perms.usage_rights_pdf15 else {
        panic!("expected a direct /UR dictionary");
    };
    assert_eq!(usage_rights.get(b"Type"), Some(&Object::name("Sig")));
    assert_eq!(usage_rights.get(b"Extra"), Some(&Object::Integer(1)));
    let Some(Object::Dictionary(certification)) = &perms.certification else {
        panic!("expected a direct /CR dictionary");
    };
    assert_eq!(
        certification.get(b"Certified"),
        Some(&Object::Boolean(true))
    );
}

#[test]
fn catalog_permissions_accepts_an_indirect_dictionary_and_unknown_keys() {
    let document = open(
        "<< /Type /Catalog /Pages 2 0 R /Perms 4 0 R >>",
        &["<< /DocMDP << /Type /Sig >> /Bogus << >> >>"],
    );
    let permissions = document.catalog_permissions().expect("permissions");
    let Some(perms) = permissions else {
        panic!("expected the indirect /Perms dictionary");
    };
    let Some(Object::Dictionary(doc_mdp)) = &perms.doc_mdp else {
        panic!("expected a direct /DocMDP dictionary");
    };
    assert_eq!(doc_mdp.get(b"Type"), Some(&Object::name("Sig")));
    assert_eq!(perms.usage_rights, None);
    assert_eq!(perms.usage_rights_pdf15, None);
    assert_eq!(perms.certification, None);
}

#[test]
fn catalog_permissions_is_none_when_absent_or_null() {
    for (catalog, extra) in [
        ("<< /Type /Catalog /Pages 2 0 R >>", Vec::new()),
        ("<< /Type /Catalog /Pages 2 0 R /Perms null >>", Vec::new()),
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms 4 0 R >>",
            vec!["null"],
        ),
    ] {
        let document = open(catalog, &extra);
        assert_eq!(document.catalog_permissions().expect("permissions"), None);
    }
}

#[test]
fn catalog_permissions_refuses_non_dictionary_perms_and_malformed_entries() {
    for (catalog, extra, expected) in [
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms [ << >> ] >>",
            vec![],
            "/Perms must be a dictionary",
        ),
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms 5 >>",
            vec![],
            "/Perms must be a dictionary",
        ),
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms 4 0 R >>",
            vec!["42"],
            "/Perms must be a dictionary",
        ),
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 5 >> >>",
            vec![],
            "a /Perms /DocMDP entry must be a dictionary",
        ),
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 /Name >> >>",
            vec![],
            "a /Perms /UR3 entry must be a dictionary",
        ),
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms << /UR 4 0 R >> >>",
            vec!["[1 2]"],
            "a /Perms /UR entry must be a dictionary",
        ),
        (
            "<< /Type /Catalog /Pages 2 0 R /Perms << /CR 5 >> >>",
            vec![],
            "a /Perms /CR entry must be a dictionary",
        ),
    ] {
        let document = open(catalog, &extra);
        malformed(&document, expected);
    }
}

#[test]
fn catalog_permissions_refuses_more_than_4096_entries() {
    let mut entries = String::new();
    for index in 0..4097 {
        entries.push_str(&format!("/K{index} << >> "));
    }
    let direct = format!("<< /Type /Catalog /Pages 2 0 R /Perms << {entries} >> >>");
    let indirect = open(
        "<< /Type /Catalog /Pages 2 0 R /Perms 4 0 R >>",
        &[&format!("<< {entries} >>")],
    );
    for document in [open(&direct, &[]), indirect] {
        assert!(matches!(
            document.catalog_permissions(),
            Err(Error::TooMany {
                what: "/Perms entries",
                limit: 4096
            })
        ));
    }
}

#[test]
fn catalog_permissions_follows_indirect_reference_chains() {
    let document = open(
        "<< /Type /Catalog /Pages 2 0 R /Perms 4 0 R >>",
        &["5 0 R", "<< /DocMDP 6 0 R >>", "7 0 R", "<< /Type /Sig >>"],
    );
    let perms = document
        .catalog_permissions()
        .expect("permissions")
        .expect("present");
    assert_eq!(perms.doc_mdp, Some(Object::Reference(ObjectId::new(6, 0))));
    assert_eq!(perms.usage_rights, None);
    assert_eq!(perms.usage_rights_pdf15, None);
    assert_eq!(perms.certification, None);
}

#[test]
fn catalog_permissions_refuses_cyclic_and_over_deep_reference_chains() {
    let perms_cycle = open(
        "<< /Type /Catalog /Pages 2 0 R /Perms 4 0 R >>",
        &["5 0 R", "4 0 R"],
    );
    malformed(&perms_cycle, "a cyclic indirect reference");

    let entry_cycle = open(
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> >>",
        &["5 0 R", "4 0 R"],
    );
    malformed(&entry_cycle, "a cyclic indirect reference");

    let mut extra: Vec<String> = (4..=20)
        .map(|number| format!("{} 0 R", number + 1))
        .collect();
    extra.push("<< /DocMDP << /Type /Sig >> >>".to_owned());
    let refs: Vec<&str> = extra.iter().map(String::as_str).collect();
    let over_deep = open("<< /Type /Catalog /Pages 2 0 R /Perms 4 0 R >>", &refs);
    malformed(&over_deep, "an indirect reference chain deeper than 16");
}
