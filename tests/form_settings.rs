//! AcroForm document settings (§12.7.2): `/NeedAppearances` and `/SigFlags`.

use pdf2::{Document, MutableDocument};

fn build_pdf(objects: &[&str]) -> Vec<u8> {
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

fn with_form(entries: &str) -> Vec<u8> {
    let acro = if entries.is_empty() {
        String::from("<< /Fields [] >>")
    } else {
        format!("<< /Fields [] {entries} >>")
    };
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        &acro,
    ])
}

#[test]
fn absent_settings_return_defaults() {
    for bytes in [
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ]),
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm null >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ]),
        with_form(""),
        with_form("/NeedAppearances null /SigFlags null"),
    ] {
        let document = Document::open(&bytes[..]).expect("opens");
        assert!(
            !document.form_need_appearances().expect("need appearances"),
            "/NeedAppearances defaults to false"
        );
        assert_eq!(
            document.form_signature_flags().expect("signature flags"),
            0,
            "/SigFlags defaults to zero"
        );
    }
}

#[test]
fn settings_read_present_values() {
    let true_doc = Document::open(with_form("/NeedAppearances true /SigFlags 3")).expect("opens");
    assert!(true_doc.form_need_appearances().expect("need appearances"));
    assert_eq!(true_doc.form_signature_flags().expect("signature flags"), 3);

    let false_doc = Document::open(with_form("/NeedAppearances false /SigFlags 2")).expect("opens");
    assert!(!false_doc.form_need_appearances().expect("need appearances"));
    assert_eq!(
        false_doc.form_signature_flags().expect("signature flags"),
        2
    );
}

#[test]
fn non_boolean_need_appearances_is_refused() {
    for value in ["1", "/True", "(yes)", "[true]"] {
        let document =
            Document::open(with_form(&format!("/NeedAppearances {value}"))).expect("opens");
        assert!(
            document.form_need_appearances().is_err(),
            "/NeedAppearances {value} must be refused"
        );
    }
}

#[test]
fn invalid_signature_flags_are_refused() {
    for value in ["/true", "1.5", "4", "(3)", "[3]"] {
        let document = Document::open(with_form(&format!("/SigFlags {value}"))).expect("opens");
        assert!(
            document.form_signature_flags().is_err(),
            "/SigFlags {value} must be refused"
        );
    }
}

#[test]
fn settings_round_trip_through_existing_setters() {
    let document = Document::open(with_form("")).expect("opens");
    assert!(!document.form_need_appearances().expect("initial need"));
    assert_eq!(document.form_signature_flags().expect("initial flags"), 0);

    let mut edit = MutableDocument::new(Document::open(with_form("")).expect("reopen"));
    edit.set_form_need_appearances(true)
        .expect("set need appearances");
    edit.set_form_signature_flags(3)
        .expect("set signature flags");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert!(reopened.form_need_appearances().expect("need appearances"));
    assert_eq!(reopened.form_signature_flags().expect("signature flags"), 3);

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_form_need_appearances(false)
        .expect("clear need appearances");
    clear
        .set_form_signature_flags(1)
        .expect("set signature flags 1");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert!(!reopened.form_need_appearances().expect("need appearances"));
    assert_eq!(reopened.form_signature_flags().expect("signature flags"), 1);
}

#[test]
fn malformed_acroform_matches_existing_form_readers() {
    for bytes in [
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm [1 2] >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ]),
        build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "[1 2]",
        ]),
    ] {
        let document = Document::open(&bytes[..]).expect("opens");
        assert!(pdf2::fields(&document).is_err());
        assert!(document.form_default_appearance().is_err());
        assert!(document.form_need_appearances().is_err());
        assert!(document.form_signature_flags().is_err());
    }
}
