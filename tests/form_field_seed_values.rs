//! Form field `/SV` seed-value dictionary reading and authoring
//! (§12.7.3; ISO 32000-1 Table 234, ISO 32000-2 Table 237).

use std::collections::BTreeMap;

use pdf2::{
    Document, FieldSeedValue, MutableDocument, Object, SeedValueCertificate, SeedValueTimestamp,
};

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

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn field_pdf(field_body: &str) -> Vec<u8> {
    pdf(&strings(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        field_body,
    ]))
}

fn authoring_pdf() -> Vec<u8> {
    field_pdf(
        "<< /FT /Sig /T (Sig) /TU (Sign here) /Custom (keep) \
         /SV << /Type /SV /Ff 1 /Filter /Old /Private (keep) >> >>",
    )
}

fn sample_seed() -> FieldSeedValue {
    let mut dn = BTreeMap::new();
    dn.insert("CN".to_owned(), "Alice".to_owned());
    dn.insert("O".to_owned(), "Example".to_owned());
    FieldSeedValue {
        flags: 2,
        filter: Some("Adobe.PPKLite".to_owned()),
        sub_filter: vec!["adbe.pkcs7.detached".to_owned()],
        digest_method: vec!["SHA256".to_owned()],
        version: Some(2),
        cert: Some(SeedValueCertificate {
            flags: 1,
            subject: vec![vec![0x30, 0x82]],
            issuer: vec![vec![0x30, 0x00]],
            oid: vec![vec![0x06, 0x0A]],
            subject_dn: vec![dn],
            key_usage: vec!["1XXXXXXXX".to_owned()],
            url: Some("https://ca.example/".to_owned()),
            url_type: Some("Browser".to_owned()),
            signature_policy_oid: Some("2.16.840.1.113733.1.7.1.1".to_owned()),
            signature_policy_hash_value: Some("abc123".to_owned()),
            signature_policy_hash_algorithm: Some("SHA256".to_owned()),
            signature_policy_commitment_type: vec!["proofOfOrigin".to_owned(), String::new()],
        }),
        reasons: vec!["Approved".to_owned()],
        mdp: Some(1),
        timestamp: Some(SeedValueTimestamp {
            url: Some("https://ts.example/rfc3161".to_owned()),
            required: true,
        }),
        legal_attestation: vec!["I agree".to_owned()],
        add_rev_info: true,
        lock_document: Some("true".to_owned()),
        appearance_filter: Some("Standard".to_owned()),
    }
}

#[test]
fn field_seed_value_reads_modeled_entries_and_indirect_values() {
    let objects = strings(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R 4 0 R] >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        "<< /FT /Sig /T (Sig) /SV 10 0 R >>",
        "<< /FT /Sig /T (Empty) >>",
        "null",
        "null",
        "null",
        "null",
        "null",
        "<< /Type /SV /Ff 12 0 R /Filter 13 0 R \
         /SubFilter [/adbe.pkcs7.detached /adbe.x509.rsa_sha1] \
         /DigestMethod [/SHA256 /SHA512] /V 3 /Cert 11 0 R \
         /Reasons [(Approved) (Reviewed)] /MDP << /P 2 >> /TimeStamp 14 0 R \
         /LegalAttestation [(I agree)] /AddRevInfo true /LockDocument /auto \
         /AppearanceFilter (Standard) >>",
        "<< /Type /SVCert /Ff 5 /Subject [<3082>] /Issuer [<3000>] /OID [<060A>] \
         /SubjectDN [<< /CN (Alice) /O (Example) >>] /KeyUsage [(1XXXXXXXX)] \
         /URL (https://ca.example/) /URLType /Browser \
         /SignaturePolicyOID (2.16.840.1.113733.1.7.1.1) \
         /SignaturePolicyHashValue (abc123) /SignaturePolicyHashAlgorithm /SHA256 \
         /SignaturePolicyCommitmentType [(proofOfOrigin) ()] >>",
        "3",
        "/PPKLite",
        "<< /URL (https://ts.example/rfc3161) /Ff 1 >>",
    ]);
    let document = Document::open(pdf(&objects)).expect("opens");
    let seed = document
        .field_seed_value("Sig")
        .expect("read")
        .expect("present");
    assert_eq!(seed.flags, 3);
    assert_eq!(seed.filter.as_deref(), Some("PPKLite"));
    assert_eq!(
        seed.sub_filter,
        vec!["adbe.pkcs7.detached", "adbe.x509.rsa_sha1"]
    );
    assert_eq!(seed.digest_method, vec!["SHA256", "SHA512"]);
    assert_eq!(seed.version, Some(3));
    let cert = seed.cert.as_ref().expect("certificate seed value");
    assert_eq!(cert.flags, 5);
    assert_eq!(cert.subject, vec![vec![0x30, 0x82]]);
    assert_eq!(cert.issuer, vec![vec![0x30, 0x00]]);
    assert_eq!(cert.oid, vec![vec![0x06, 0x0A]]);
    assert_eq!(cert.subject_dn.len(), 1);
    assert_eq!(
        cert.subject_dn[0].get("CN").map(String::as_str),
        Some("Alice")
    );
    assert_eq!(
        cert.subject_dn[0].get("O").map(String::as_str),
        Some("Example")
    );
    assert_eq!(cert.key_usage, vec!["1XXXXXXXX"]);
    assert_eq!(cert.url.as_deref(), Some("https://ca.example/"));
    assert_eq!(cert.url_type.as_deref(), Some("Browser"));
    assert_eq!(
        cert.signature_policy_oid.as_deref(),
        Some("2.16.840.1.113733.1.7.1.1")
    );
    assert_eq!(cert.signature_policy_hash_value.as_deref(), Some("abc123"));
    assert_eq!(
        cert.signature_policy_hash_algorithm.as_deref(),
        Some("SHA256")
    );
    assert_eq!(
        cert.signature_policy_commitment_type,
        vec!["proofOfOrigin", ""]
    );
    assert_eq!(seed.reasons, vec!["Approved", "Reviewed"]);
    assert_eq!(seed.mdp, Some(2));
    let timestamp = seed.timestamp.as_ref().expect("timestamp");
    assert_eq!(timestamp.url.as_deref(), Some("https://ts.example/rfc3161"));
    assert!(timestamp.required);
    assert_eq!(seed.legal_attestation, vec!["I agree"]);
    assert!(seed.add_rev_info);
    assert_eq!(seed.lock_document.as_deref(), Some("auto"));
    assert_eq!(seed.appearance_filter.as_deref(), Some("Standard"));

    assert_eq!(document.field_seed_value("Empty").expect("read"), None);
    assert!(
        document.field_seed_value("Missing").is_err(),
        "an unknown field is an error"
    );
}

#[test]
fn set_and_clear_field_seed_value_preserve_unrelated_keys() {
    let mut edit = MutableDocument::new(Document::open(authoring_pdf()).expect("opens"));
    let seed = sample_seed();
    edit.set_field_seed_value("Sig", &seed).expect("set");
    let updated = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(updated.field_seed_value("Sig").expect("read"), Some(seed));

    let field = pdf2::field(&updated, "Sig")
        .expect("lookup")
        .expect("field");
    let dict = field.dict(&updated).expect("dict");
    assert!(matches!(
        dict.get(b"TU"),
        Some(Object::String(value)) if value.as_bytes() == b"Sign here"
    ));
    assert!(matches!(
        dict.get(b"Custom"),
        Some(Object::String(value)) if value.as_bytes() == b"keep"
    ));
    let Some(Object::Dictionary(sv)) = dict.get(b"SV") else {
        panic!("field must keep a /SV dictionary");
    };
    assert!(matches!(
        sv.get(b"Private"),
        Some(Object::String(value)) if value.as_bytes() == b"keep"
    ));
    assert!(
        !sv.contains_key(b"Old"),
        "the old /Filter must be replaced, not merged as an unknown key"
    );

    let mut edit = MutableDocument::new(updated);
    edit.set_field_seed_value("Sig", &FieldSeedValue::default())
        .expect("clear modeled entries");
    let cleared = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(
        cleared.field_seed_value("Sig").expect("read"),
        Some(FieldSeedValue::default()),
        "only the unmodeled /Private key remains in /SV"
    );

    let mut edit = MutableDocument::new(cleared);
    edit.clear_field_seed_value("Sig").expect("clear /SV");
    let cleared = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    assert_eq!(cleared.field_seed_value("Sig").expect("read"), None);
    let field = pdf2::field(&cleared, "Sig")
        .expect("lookup")
        .expect("field");
    let dict = field.dict(&cleared).expect("dict");
    assert!(!dict.contains_key(b"SV"));
    assert!(matches!(
        dict.get(b"TU"),
        Some(Object::String(value)) if value.as_bytes() == b"Sign here"
    ));
}

#[test]
fn field_seed_value_malformed_entries_are_refused() {
    let cases = [
        "5",
        "<< /Type /Wrong >>",
        "<< /Ff -1 >>",
        "<< /Ff (x) >>",
        "<< /Ff 1024 >>",
        "<< /Filter 5 >>",
        "<< /Filter / >>",
        "<< /Filter () >>",
        "<< /SubFilter (x) >>",
        "<< /SubFilter [/ok 5] >>",
        "<< /DigestMethod [/SHA256 (x)] >>",
        "<< /V 0 >>",
        "<< /V 4 >>",
        "<< /V (3) >>",
        "<< /Reasons [(ok) 1] >>",
        "<< /MDP (x) >>",
        "<< /MDP << /P 4 >> >>",
        "<< /TimeStamp (x) >>",
        "<< /TimeStamp << /Ff 2 >> >>",
        "<< /TimeStamp << /URL (caf\\351) >> >>",
        "<< /AddRevInfo (true) >>",
        "<< /LockDocument /maybe >>",
        "<< /LockDocument (auto) >>",
        "<< /AppearanceFilter 5 >>",
        "<< /Cert 5 >>",
        "<< /Cert << /Type /Wrong >> >>",
        "<< /Cert << /Ff 128 >> >>",
        "<< /Cert << /Subject (x) >> >>",
        "<< /Cert << /KeyUsage [(ok) 5] >> >>",
        "<< /Cert << /SubjectDN [<< /bad-name (x) >>] >> >>",
        "<< /Cert << /URL (caf\\351) >> >>",
    ];
    for case in cases {
        let body = format!("<< /FT /Sig /T (Sig) /SV {case} >>");
        let document = Document::open(field_pdf(&body)).expect("opens");
        assert!(
            document.field_seed_value("Sig").is_err(),
            "/SV {case} must be refused"
        );
    }
}

#[test]
fn field_seed_value_caps_arrays_dictionaries_and_strings() {
    let names = " /A".repeat(4097);
    let body = format!("<< /FT /Sig /T (Sig) /SV << /SubFilter [{names}] >> >>");
    let document = Document::open(field_pdf(&body)).expect("opens");
    assert!(matches!(
        document.field_seed_value("Sig"),
        Err(pdf2::Error::TooMany { .. })
    ));

    let mut body = String::from("<< /FT /Sig /T (Sig) /SV << ");
    for index in 0..4097 {
        body.push_str(&format!("/K{index} 1 "));
    }
    body.push_str(">> >>");
    let document = Document::open(field_pdf(&body)).expect("opens");
    assert!(matches!(
        document.field_seed_value("Sig"),
        Err(pdf2::Error::TooMany { .. })
    ));

    let long = "a".repeat(4097);
    let body = format!("<< /FT /Sig /T (Sig) /SV << /Reasons [({long})] >> >>");
    let document = Document::open(field_pdf(&body)).expect("opens");
    assert!(matches!(
        document.field_seed_value("Sig"),
        Err(pdf2::Error::TooMany { .. })
    ));
}

#[test]
fn set_field_seed_value_validates_atomically() {
    let base = Document::open(authoring_pdf()).expect("opens");
    let mut edit = MutableDocument::new(base);

    assert!(
        edit.set_field_seed_value("Missing", &sample_seed())
            .is_err()
    );
    assert!(edit.clear_field_seed_value("Missing").is_err());

    let mut bad = FieldSeedValue {
        flags: 0x200,
        ..Default::default()
    };
    assert!(edit.set_field_seed_value("Sig", &bad).is_err());
    bad = FieldSeedValue {
        version: Some(4),
        ..Default::default()
    };
    assert!(edit.set_field_seed_value("Sig", &bad).is_err());
    bad = FieldSeedValue {
        mdp: Some(4),
        ..Default::default()
    };
    assert!(edit.set_field_seed_value("Sig", &bad).is_err());
    bad = FieldSeedValue {
        lock_document: Some("maybe".to_owned()),
        ..Default::default()
    };
    assert!(edit.set_field_seed_value("Sig", &bad).is_err());
    bad = FieldSeedValue {
        filter: Some(String::new()),
        ..Default::default()
    };
    assert!(edit.set_field_seed_value("Sig", &bad).is_err());
    bad = FieldSeedValue {
        timestamp: Some(SeedValueTimestamp {
            url: Some("not ascii\u{e9}".to_owned()),
            required: false,
        }),
        ..Default::default()
    };
    assert!(edit.set_field_seed_value("Sig", &bad).is_err());
    bad = FieldSeedValue {
        cert: Some(SeedValueCertificate {
            flags: 0x10,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(
        edit.set_field_seed_value("Sig", &bad).is_err(),
        "certificate /Ff bit 5 is reserved"
    );

    let saved = Document::open(edit.save_incremental().expect("save")).expect("reopens");
    let seed = saved
        .field_seed_value("Sig")
        .expect("read")
        .expect("unchanged");
    assert_eq!(seed.flags, 1);
    assert_eq!(seed.filter.as_deref(), Some("Old"));
}
