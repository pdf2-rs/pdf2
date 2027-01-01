//! AcroForm `/DR` non-font resource alias tests (§12.7.2, Table 218).

use pdf2::{Document, Error, FormDefaultResourceAlias, ObjectId};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

fn document_with_acro(acro: &str, extra: &[String]) -> Document {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>".to_string(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_string(),
        acro.to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_string(),
    ];
    objects.extend_from_slice(extra);
    Document::open(build_pdf(&objects)).expect("opens")
}

fn alias(
    alias: &str,
    object_id: Option<ObjectId>,
    subtype: Option<&str>,
) -> FormDefaultResourceAlias {
    FormDefaultResourceAlias {
        alias: alias.to_string(),
        object_id,
        subtype: subtype.map(str::to_string),
    }
}

#[test]
fn reads_each_alias_category_with_object_ids_and_subtype_summaries() {
    let document = document_with_acro(
        "<< /Fields [] /DR << /ExtGState << /GS 5 0 R >> /Pattern << /Pat 6 0 R >> /Shading << /Sh 7 0 R >> /XObject << /Im 8 0 R >> /Properties << /OC 9 0 R >> >> >>",
        &[
            "<< /Type /ExtGState /CA 0.5 >>".to_string(),
            "<< /Type /Pattern /PatternType 2 /Shading 7 0 R >>".to_string(),
            "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 100 0] >>".to_string(),
            "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /Length 0 >>\nstream\n\nendstream".to_string(),
            "<< /Type /OCG /Name (Layer) >>".to_string(),
        ],
    );
    let detail = document.form_default_resource_aliases().expect("aliases");
    assert_eq!(
        detail.ext_gstates,
        vec![alias("GS", Some(ObjectId::new(5, 0)), Some("ExtGState"))]
    );
    assert_eq!(
        detail.patterns,
        vec![alias("Pat", Some(ObjectId::new(6, 0)), Some("Shading"))]
    );
    assert_eq!(
        detail.shadings,
        vec![alias("Sh", Some(ObjectId::new(7, 0)), Some("2"))]
    );
    assert_eq!(
        detail.xobjects,
        vec![alias("Im", Some(ObjectId::new(8, 0)), Some("Image"))]
    );
    assert_eq!(
        detail.properties,
        vec![alias("OC", Some(ObjectId::new(9, 0)), Some("OCG"))]
    );
}

#[test]
fn reads_indirect_dr_categories_direct_entries_and_subtype_variants() {
    let document = document_with_acro(
        "<< /Fields [] /DR 5 0 R >>",
        &[
            "<< /ExtGState 6 0 R /Pattern << /Tile << /PatternType 1 >> >> /XObject << /Form << /Type /XObject /Subtype /Form >> >> /Properties << /State << /Subtype /OCMD >> >> >>".to_string(),
            "<< /GS << /Type /ExtGState >> >>".to_string(),
        ],
    );
    // Object 5 is the indirect /DR; object 6 is the indirect /ExtGState map.
    let detail = document.form_default_resource_aliases().expect("aliases");
    assert_eq!(
        detail.ext_gstates,
        vec![alias("GS", None, Some("ExtGState"))]
    );
    assert_eq!(detail.patterns, vec![alias("Tile", None, Some("Tiling"))]);
    assert_eq!(detail.xobjects, vec![alias("Form", None, Some("Form"))]);
    assert_eq!(detail.properties, vec![alias("State", None, Some("OCMD"))]);
    assert!(detail.shadings.is_empty());
}

#[test]
fn missing_and_null_forms_dr_and_categories_yield_empty_details() {
    let plain = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_string(),
    ]);
    let document = Document::open(plain).expect("plain opens");
    let detail = document
        .form_default_resource_aliases()
        .expect("no form aliases");
    assert_eq!(detail.ext_gstates, Vec::new());
    assert_eq!(detail.patterns, Vec::new());
    assert_eq!(detail.shadings, Vec::new());
    assert_eq!(detail.xobjects, Vec::new());
    assert_eq!(detail.properties, Vec::new());

    for acro in [
        "<< /Fields [] >>",
        "<< /Fields [] /DR null >>",
        "<< /Fields [] /DR << /ExtGState null /Pattern null /Shading null /XObject null /Properties null >> >>",
    ] {
        let document = document_with_acro(acro, &[]);
        let detail = document
            .form_default_resource_aliases()
            .expect("empty aliases");
        assert_eq!(detail, Default::default(), "for {acro}");
    }
}

#[test]
fn malformed_dr_categories_entries_and_summaries_are_refused() {
    let cases = [
        (
            "<< /Fields [] /DR 42 >>",
            "/AcroForm /DR must be a dictionary",
        ),
        (
            "<< /Fields [] /DR << /ExtGState 42 >> >>",
            "an /AcroForm /DR /ExtGState must be a dictionary",
        ),
        (
            "<< /Fields [] /DR << /Pattern [] >> >>",
            "an /AcroForm /DR /Pattern must be a dictionary",
        ),
        (
            "<< /Fields [] /DR << /Shading 42 >> >>",
            "an /AcroForm /DR /Shading must be a dictionary",
        ),
        (
            "<< /Fields [] /DR << /XObject 42 >> >>",
            "an /AcroForm /DR /XObject must be a dictionary",
        ),
        (
            "<< /Fields [] /DR << /Properties 42 >> >>",
            "an /AcroForm /DR /Properties must be a dictionary",
        ),
        (
            "<< /Fields [] /DR << /ExtGState << / 5 0 R >> >> >>",
            "an /AcroForm /DR /ExtGState alias must not be empty",
        ),
        (
            "<< /Fields [] /DR << /XObject << /Im 42 >> >> >>",
            "an /AcroForm /DR /XObject entry must be a dictionary or stream",
        ),
        (
            "<< /Fields [] /DR << /XObject << /Im 5 0 R >> >> >>",
            "an /AcroForm /DR /XObject entry must be a dictionary or stream",
        ),
        (
            "<< /Fields [] /DR << /XObject << /Im null >> >> >>",
            "an /AcroForm /DR /XObject entry must be a dictionary or stream",
        ),
        (
            "<< /Fields [] /DR << /XObject << /Im << /Subtype 5 >> >> >> >>",
            "an /AcroForm /DR /XObject /Subtype must be a name",
        ),
        (
            "<< /Fields [] /DR << /Pattern << /P << /PatternType 3 >> >> >> >>",
            "an /AcroForm /DR /Pattern /PatternType must be 1 or 2",
        ),
        (
            "<< /Fields [] /DR << /Shading << /S << /ShadingType 9 >> >> >> >>",
            "an /AcroForm /DR /Shading /ShadingType must be between 1 and 7",
        ),
    ];
    for (acro, expected) in cases {
        let document = document_with_acro(acro, &["42".to_string()]);
        match document.form_default_resource_aliases() {
            Err(Error::Malformed { what, .. }) => {
                assert_eq!(what, expected, "for {acro}");
            }
            other => panic!("expected malformed for {acro}, got {other:?}"),
        }
    }

    let missing = document_with_acro("<< /Fields [] /DR << /XObject << /Im 99 0 R >> >> >>", &[]);
    match missing.form_default_resource_aliases() {
        Err(Error::Malformed { what, .. }) => assert!(what.contains("cross-reference"), "{what}"),
        other => panic!("expected missing-object refusal, got {other:?}"),
    }

    let cycle = document_with_acro(
        "<< /Fields [] /DR << /XObject << /Im 5 0 R >> >> >>",
        &["5 0 R".to_string()],
    );
    match cycle.form_default_resource_aliases() {
        Err(Error::Malformed { what, .. }) => assert!(what.contains("cycle"), "{what}"),
        other => panic!("expected cycle refusal, got {other:?}"),
    }
}

#[test]
fn over_cap_dr_and_category_entries_are_refused() {
    let mut dr = String::from("<< ");
    for index in 0..=4096 {
        dr.push_str(&format!("/K{index} 1 "));
    }
    dr.push_str(">>");
    let document = document_with_acro(&format!("<< /Fields [] /DR {dr} >>"), &[]);
    match document.form_default_resource_aliases() {
        Err(Error::TooMany { what, limit }) => {
            assert_eq!(what, "/AcroForm /DR entries");
            assert_eq!(limit, 4096);
        }
        other => panic!("expected over-cap /DR refusal, got {other:?}"),
    }

    let mut aliases = String::new();
    for index in 0..=4096 {
        aliases.push_str(&format!("/X{index} 5 0 R "));
    }
    let document = document_with_acro(
        &format!("<< /Fields [] /DR << /XObject << {aliases}>> >> >>"),
        &["<< /Subtype /Image >>".to_string()],
    );
    match document.form_default_resource_aliases() {
        Err(Error::TooMany { what, limit }) => {
            assert_eq!(what, "/AcroForm /DR /XObject entries");
            assert_eq!(limit, 4096);
        }
        other => panic!("expected over-cap /XObject refusal, got {other:?}"),
    }
}
