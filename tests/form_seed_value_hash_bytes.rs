//! `/SignaturePolicyHashValue` preserves arbitrary PDF string bytes.

use pdf2::{Document, MutableDocument, Object};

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

fn field_pdf(field_body: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        field_body.to_owned(),
    ])
}

#[test]
fn signature_policy_hash_value_preserves_arbitrary_bytes() {
    let source = field_pdf(
        "<< /FT /Sig /T (Sig) \
         /SV << /Type /SV /Cert << /SignaturePolicyHashValue <00FF80FE> >> >> >>",
    );
    let document = Document::open(source).expect("opens");
    let seed = document
        .field_seed_value("Sig")
        .expect("reads")
        .expect("present");
    let cert = seed.cert.as_ref().expect("certificate seed value");
    assert_eq!(
        cert.signature_policy_hash_value_bytes(),
        Some(vec![0x00, 0xFF, 0x80, 0xFE])
    );
    assert_eq!(
        cert.signature_policy_hash_value.as_deref(),
        Some("\u{0}\u{ff}\u{80}\u{fe}")
    );

    let authoring = field_pdf("<< /FT /Sig /T (Sig) /SV << /Type /SV >> >>");
    let mut edit = MutableDocument::new(Document::open(authoring).expect("opens"));
    edit.set_field_seed_value("Sig", &seed).expect("writes");
    let saved = Document::open(edit.save_incremental().expect("saves")).expect("reopens");
    let reread = saved
        .field_seed_value("Sig")
        .expect("reads")
        .expect("present");
    assert_eq!(reread, seed);

    let field = pdf2::field(&saved, "Sig").expect("lookup").expect("field");
    let dict = field.dict(&saved).expect("dict");
    let Some(Object::Dictionary(sv)) = dict.get(b"SV") else {
        panic!("field must have a /SV dictionary");
    };
    let Some(Object::Dictionary(cert_dict)) = sv.get(b"Cert") else {
        panic!("seed value must have a /Cert dictionary");
    };
    let Some(Object::String(hash)) = cert_dict.get(b"SignaturePolicyHashValue") else {
        panic!("certificate seed value must have a /SignaturePolicyHashValue string");
    };
    assert_eq!(hash.as_bytes(), [0x00, 0xFF, 0x80, 0xFE]);
}
