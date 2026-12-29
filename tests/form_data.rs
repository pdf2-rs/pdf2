//! Form-data export/import: text, button, choice, defaults and atomic refusals.

use pdf2::{ChoiceOption, Document, FieldKind, FormData, FormDataField, MutableDocument};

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

fn form_pdf() -> Vec<u8> {
    let empty = "<< /Length 0 >>\nstream\n\nendstream";
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 13 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [7 0 R] >>",
        "<< /FT /Tx /T (Name) /V (Old) /DV (Default) >>",
        "<< /FT /Tx /T (Locked) /V (Original) /Ff 1 >>",
        "<< /FT /Btn /T (Agree) /V /Off /Kids [7 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [0 0 10 10] \
         /AP << /N << /Off 8 0 R /On 9 0 R >> >> >>",
        empty,
        empty,
        "<< /FT /Ch /T (Pick) /Opt [(alpha) [(beta) (Beta)]] /V (beta) /DV (alpha) >>",
        "<< /FT /Ch /T (Tags) /Ff 2097152 /Opt [(one) (two) (three)] /V [(one) (three)] >>",
        "<< /FT /Sig /T (Seal) /V () >>",
        "<< /Fields [4 0 R 5 0 R 6 0 R 10 0 R 11 0 R 12 0 R] >>",
    ])
}

fn opened() -> Document {
    Document::open(form_pdf()).expect("form fixture opens")
}

fn field<'a>(data: &'a FormData, name: &str) -> &'a FormDataField {
    data.fields
        .iter()
        .find(|field| field.name == name)
        .unwrap_or_else(|| panic!("field {name}"))
}

#[test]
fn export_reads_names_kinds_values_defaults_and_choices() {
    let data = opened().form_data().expect("export");
    let names: Vec<&str> = data
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect();
    assert_eq!(names, ["Name", "Locked", "Agree", "Pick", "Tags", "Seal"]);

    let name = field(&data, "Name");
    assert_eq!(name.kind, FieldKind::Text);
    assert_eq!(name.value.as_deref(), Some("Old"));
    assert_eq!(name.default.as_deref(), Some("Default"));
    assert!(name.values.is_empty() && name.choices.is_empty());

    let locked = field(&data, "Locked");
    assert_eq!(locked.value.as_deref(), Some("Original"));
    assert_eq!(locked.default, None);

    let agree = field(&data, "Agree");
    assert_eq!(agree.kind, FieldKind::Button);
    assert_eq!(agree.value.as_deref(), Some("Off"));
    assert!(agree.values.is_empty() && agree.choices.is_empty());

    let pick = field(&data, "Pick");
    assert_eq!(pick.kind, FieldKind::Choice);
    assert_eq!(pick.value.as_deref(), Some("beta"));
    assert_eq!(pick.values, ["beta"]);
    assert_eq!(pick.default.as_deref(), Some("alpha"));
    assert_eq!(pick.choices.len(), 2);
    assert_eq!(pick.choices[0].export, "alpha");
    assert_eq!(pick.choices[0].display, "alpha");
    assert_eq!(pick.choices[1].export, "beta");
    assert_eq!(pick.choices[1].display, "Beta");

    let tags = field(&data, "Tags");
    assert_eq!(tags.values, ["one", "three"]);
    assert_eq!(tags.value.as_deref(), Some("one"));

    let seal = field(&data, "Seal");
    assert_eq!(seal.kind, FieldKind::Signature);
    assert_eq!(seal.value, None);
    assert_eq!(seal.default, None);
}

#[test]
fn import_round_trips_text_button_and_choice_values() {
    let mut data = opened().form_data().expect("export");
    field_mut(&mut data, "Name").value = Some("Ada".to_owned());
    field_mut(&mut data, "Agree").value = Some("On".to_owned());
    let pick = field_mut(&mut data, "Pick");
    pick.value = Some("alpha".to_owned());
    pick.values = vec!["alpha".to_owned()];
    let tags = field_mut(&mut data, "Tags");
    tags.value = Some("two".to_owned());
    tags.values = vec!["two".to_owned(), "three".to_owned()];

    let mut edit = MutableDocument::new(opened());
    edit.import_form_data(&data).expect("import");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.form_data().expect("re-export"), data);
}

fn field_mut<'a>(data: &'a mut FormData, name: &str) -> &'a mut FormDataField {
    data.fields
        .iter_mut()
        .find(|field| field.name == name)
        .unwrap_or_else(|| panic!("field {name}"))
}

fn refused_import(data: &FormData, needle: &str) {
    let mut edit = MutableDocument::new(opened());
    let error = edit.import_form_data(data).expect_err("import refused");
    let message = error.to_string();
    assert!(message.contains(needle), "{message}");
    assert!(edit.changes().is_empty(), "refusal left overlay changes");
}

#[test]
fn import_refuses_unknown_wrong_kind_read_only_and_late_choice_atomically() {
    let base = opened().form_data().expect("export");

    // A valid first change followed by an unknown name; the first change rolls back.
    let mut data = base.clone();
    field_mut(&mut data, "Name").value = Some("Ada".to_owned());
    data.fields.push(FormDataField {
        name: "NoSuchField".to_owned(),
        kind: FieldKind::Text,
        value: Some("x".to_owned()),
        values: Vec::new(),
        default: None,
        choices: Vec::new(),
    });
    refused_import(&data, "NoSuchField");

    // The declared kind disagrees with the field's kind.
    let mut data = base.clone();
    field_mut(&mut data, "Name").value = Some("Ada".to_owned());
    let agree = field_mut(&mut data, "Agree");
    agree.kind = FieldKind::Text;
    agree.value = Some("x".to_owned());
    refused_import(&data, "Agree");

    // A read-only field refuses a different value.
    let mut data = base.clone();
    field_mut(&mut data, "Name").value = Some("Ada".to_owned());
    field_mut(&mut data, "Locked").value = Some("Changed".to_owned());
    refused_import(&data, "read-only");

    // A choice option refusal late in the run rolls back the earlier text edit.
    let mut data = base.clone();
    field_mut(&mut data, "Name").value = Some("Ada".to_owned());
    let pick = field_mut(&mut data, "Pick");
    pick.value = Some("missing".to_owned());
    pick.values = vec!["missing".to_owned()];
    refused_import(&data, "Pick");
}

fn fdf(fields: &str) -> Vec<u8> {
    format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [{fields}] >> >>\nendobj\n\
         trailer\n<< /Root 1 0 R >>\n%%EOF\n"
    )
    .into_bytes()
}

#[test]
fn fdf_round_trips_exported_form_data_and_selected_indices() {
    let data = opened().form_data().expect("export");
    let fdf = data.to_fdf().expect("to_fdf");
    let text = String::from_utf8(fdf.clone()).expect("FDF is ASCII escaped");
    assert!(
        text.starts_with("%FDF-1.2\n1 0 obj\n<< /FDF << /Fields ["),
        "{text}"
    );
    assert!(text.ends_with("%%EOF\n"), "{text}");
    assert!(text.contains("/T (Pick) /FT /Ch"), "{text}");
    assert!(text.contains("/V (beta) /I [1]"), "{text}");
    assert!(text.contains("/V [(one) (three)] /I [0 2]"), "{text}");
    assert_eq!(FormData::from_fdf(&fdf).expect("from_fdf"), data);
}

#[test]
fn fdf_escapes_pdf_strings_and_non_ascii_and_round_trips() {
    let data = FormData {
        fields: vec![
            FormDataField {
                name: "Name (x)\\".to_owned(),
                kind: FieldKind::Text,
                value: Some("Ada (L.)\\\nline".to_owned()),
                values: Vec::new(),
                default: Some("D\\ef (ault)".to_owned()),
                choices: Vec::new(),
            },
            FormDataField {
                name: "Unicode".to_owned(),
                kind: FieldKind::Text,
                value: Some("café 世界".to_owned()),
                values: Vec::new(),
                default: None,
                choices: Vec::new(),
            },
        ],
    };
    let fdf = data.to_fdf().expect("to_fdf");
    let text = String::from_utf8(fdf.clone()).expect("FDF is ASCII escaped");
    assert!(text.contains("Name \\(x\\)\\\\"), "{text}");
    assert!(text.contains("Ada \\(L.\\)\\\\\\nline"), "{text}");
    assert!(
        text.contains("\\376\\377"),
        "UTF-16BE BOM must be escaped: {text}"
    );
    assert_eq!(FormData::from_fdf(&fdf).expect("from_fdf"), data);
}

#[test]
fn fdf_reads_selected_indices_without_a_value() {
    let fdf = fdf("<< /T (Pick) /FT /Ch /Opt [(alpha) [(beta) (Beta)]] /I [1] >>");
    let data = FormData::from_fdf(&fdf).expect("from_fdf");
    assert_eq!(data.fields.len(), 1);
    assert_eq!(data.fields[0].value.as_deref(), Some("beta"));
    assert_eq!(data.fields[0].values, ["beta"]);
    assert_eq!(data.fields[0].choices[1].display, "Beta");
}

#[test]
fn fdf_round_trips_through_document_import_with_escaped_values_and_indices() {
    let mut data = opened().form_data().expect("export");
    field_mut(&mut data, "Name").value = Some("Ada (L.)\\世界".to_owned());
    field_mut(&mut data, "Agree").value = Some("On".to_owned());
    let pick = field_mut(&mut data, "Pick");
    pick.value = Some("alpha".to_owned());
    pick.values = vec!["alpha".to_owned()];
    let tags = field_mut(&mut data, "Tags");
    tags.value = Some("two".to_owned());
    tags.values = vec!["two".to_owned(), "three".to_owned()];

    let fdf = data.to_fdf().expect("to_fdf");
    let parsed = FormData::from_fdf(&fdf).expect("from_fdf");
    assert_eq!(parsed, data);
    let mut edit = MutableDocument::new(opened());
    edit.import_form_data(&parsed).expect("import");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.form_data().expect("re-export"), data);
    let pick = pdf2::field(&reopened, "Pick")
        .expect("field read")
        .expect("Pick");
    assert_eq!(pick.selected_indices(&reopened).expect("indices"), [0]);
    let tags = pdf2::field(&reopened, "Tags")
        .expect("field read")
        .expect("Tags");
    assert_eq!(tags.selected_indices(&reopened).expect("indices"), [1, 2]);
}

#[test]
fn fdf_refuses_malformed_truncated_unknown_and_over_cap_inputs() {
    let valid = String::from_utf8(fdf("<< /T (Name) /FT /Tx /V (Ada) >>")).expect("ascii");
    let cases: Vec<(Vec<u8>, &str)> =
        vec![
        (b"%PDF-2.0\n".to_vec(), "malformed FDF header"),
        (
            b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [".to_vec(),
            "unexpected end",
        ),
        (
            b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (Name) /FT /Tx /V (Ada) >>".to_vec(),
            "unexpected end",
        ),
        (
            b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n"
                .to_vec(),
            "%%EOF",
        ),
        (
            valid.replace("<< /FDF", "<< /Extra 1 /FDF").into_bytes(),
            "unknown key /Extra",
        ),
        (
            fdf("<< /T (Name) /FT /Tx /Bogus 1 >>"),
            "unknown key /Bogus",
        ),
        (fdf("<< /FT /Tx >>"), "missing `/T`"),
        (fdf("<< /T (Name) >>"), "missing `/FT`"),
        (fdf("<< /T (Name) /FT /Bogus >>"), "unknown kind"),
        (
            fdf("<< /T (Name) /FT /Tx /V 42 >>"),
            "`/V` must be a string",
        ),
        (
            fdf("<< /T (Name) /FT /Tx /Opt [(a)] >>"),
            "only valid for choice",
        ),
        (fdf("<< /T (Pick) /FT /Ch /I [0] >>"), "requires `/Opt`"),
        (
            fdf("<< /T (Pick) /FT /Ch /Opt [(a)] /I [1] >>"),
            "out of range",
        ),
        (
            fdf("<< /T (Pick) /FT /Ch /Opt [(a) (b)] /V (a) /I [1] >>"),
            "disagree",
        ),
        (fdf("<< /T (Pick) /FT /Ch /Opt [[(a)]] >>"), "two strings"),
        (fdf("<< /T (Seal) /FT /Sig /V (x) >>"), "signature field"),
        (
            valid.replace("<< /Root 1 0 R >>", "<< /Root 2 0 R >>").into_bytes(),
            "/Root must reference",
        ),
        (
            valid
                .replace("<< /Root 1 0 R >>", "<< /Root 1 0 R /Size 1 >>")
                .into_bytes(),
            "unknown key /Size",
        ),
    ];
    for (bytes, needle) in cases {
        let error = FormData::from_fdf(&bytes).expect_err("FDF must be refused");
        let message = error.to_string();
        assert!(message.contains(needle), "{needle}: {message}");
    }

    let long = "a".repeat(4097);
    let error = FormData::from_fdf(&fdf(&format!("<< /T (Name) /FT /Tx /V ({long}) >>")))
        .expect_err("string cap");
    assert!(error.to_string().contains("limit"), "{error}");
    let options = "(o) ".repeat(4097);
    let error = FormData::from_fdf(&fdf(&format!("<< /T (Pick) /FT /Ch /Opt [{options}] >>")))
        .expect_err("option cap");
    assert!(error.to_string().contains("limit"), "{error}");
    let fields = "<< >> ".repeat(65_537);
    let error = FormData::from_fdf(&fdf(&fields)).expect_err("field cap");
    assert!(error.to_string().contains("limit"), "{error}");
}

#[test]
fn fdf_refuses_over_cap_or_mismatched_fields_when_writing() {
    let mut choices = Vec::new();
    for index in 0..=4096 {
        choices.push(ChoiceOption {
            export: format!("o{index}"),
            display: format!("o{index}"),
        });
    }
    let many = FormData {
        fields: vec![FormDataField {
            name: "Many".to_owned(),
            kind: FieldKind::Choice,
            value: None,
            values: Vec::new(),
            default: None,
            choices,
        }],
    };
    let error = many.to_fdf().expect_err("choice cap");
    assert!(error.to_string().contains("limit"), "{error}");

    let text_with_values = FormData {
        fields: vec![FormDataField {
            name: "Name".to_owned(),
            kind: FieldKind::Text,
            value: Some("v".to_owned()),
            values: vec!["v".to_owned()],
            default: None,
            choices: Vec::new(),
        }],
    };
    let error = text_with_values.to_fdf().expect_err("text values");
    assert!(error.to_string().contains("values"), "{error}");

    let conflicting = FormData {
        fields: vec![FormDataField {
            name: "Pick".to_owned(),
            kind: FieldKind::Choice,
            value: Some("a".to_owned()),
            values: vec!["b".to_owned()],
            default: None,
            choices: Vec::new(),
        }],
    };
    let error = conflicting.to_fdf().expect_err("conflict");
    assert!(error.to_string().contains("conflicting"), "{error}");

    let signature = FormData {
        fields: vec![FormDataField {
            name: "Seal".to_owned(),
            kind: FieldKind::Signature,
            value: Some("x".to_owned()),
            values: Vec::new(),
            default: None,
            choices: Vec::new(),
        }],
    };
    let error = signature.to_fdf().expect_err("signature value");
    assert!(error.to_string().contains("signature field"), "{error}");

    let long_name = FormData {
        fields: vec![FormDataField {
            name: "n".repeat(4097),
            kind: FieldKind::Text,
            value: None,
            values: Vec::new(),
            default: None,
            choices: Vec::new(),
        }],
    };
    let error = long_name.to_fdf().expect_err("name cap");
    assert!(error.to_string().contains("limit"), "{error}");
}
