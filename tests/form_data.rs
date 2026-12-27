//! Form-data export/import: text, button, choice, defaults and atomic refusals.

use pdf2::{Document, FieldKind, FormData, FormDataField, MutableDocument};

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
