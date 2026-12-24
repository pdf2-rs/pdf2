//! Library tests for wave 22 authoring: push-button fields, text-field flags,
//! AcroForm defaults, annotation rectangle differences and FreeText details.

use pdf2::{Document, FieldKind, FreeTextProperties, MutableDocument, PushButtonSpec, Rect};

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

fn plain() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn with_form() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [5 0 R] >>".into(),
        "<< /Fields [5 0 R] /DA (/Helv 10 Tf 0 g) >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 120 40] /P 3 0 R >>"
            .into(),
    ])
}

fn with_annotations() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R] >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /Contents (Note) >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] >>".into(),
    ])
}

#[test]
fn push_button_field_round_trips_with_caption_and_flags() {
    let mut edit = MutableDocument::new(Document::open(plain()).expect("opens"));
    let spec = PushButtonSpec {
        name: String::from("Submit"),
        caption: Some(String::from("Send")),
        tooltip: Some(String::from("Send the form")),
        read_only: false,
        required: true,
    };
    let id = edit
        .add_push_button_field(0, Rect::new(20.0, 20.0, 160.0, 60.0), &spec)
        .expect("add push button");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let fields = pdf2::fields(&reopened).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Submit");
    assert_eq!(fields[0].kind, FieldKind::Button);
    assert_eq!(fields[0].flags & (1 << 16), 1 << 16);
    assert_eq!(fields[0].flags & 2, 2);
    assert_eq!(fields[0].widgets.len(), 1);
    assert_eq!(
        reopened.page_annotation_details(0).expect("details").len(),
        1
    );
    let _ = id;
    let appearance = reopened.form_field_appearances().expect("appearances");
    assert_eq!(appearance[0].widgets[0].caption.as_deref(), Some("Send"));
    let duplicate = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    let mut duplicate = duplicate;
    assert!(
        duplicate
            .add_push_button_field(0, Rect::new(20.0, 80.0, 160.0, 110.0), &spec)
            .is_err()
    );
}

#[test]
fn text_field_flag_authoring_sets_the_new_bits() {
    let mut edit = MutableDocument::new(Document::open(with_form()).expect("opens"));
    edit.set_field_file_select("Name", true)
        .expect("file select");
    edit.set_field_do_not_scroll("Name", true)
        .expect("no scroll");
    edit.set_field_do_not_spell_check("Name", true)
        .expect("no spell check");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let flags = reopened.form_field_flags().expect("flags")[0];
    assert_eq!(flags & (1 << 20), 1 << 20);
    assert_eq!(flags & (1 << 23), 1 << 23);
    assert_eq!(flags & (1 << 22), 1 << 22);
    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear.set_field_do_not_scroll("Name", false).expect("clear");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let flags = reopened.form_field_flags().expect("flags")[0];
    assert_eq!(flags & (1 << 23), 0);
    assert_eq!(flags & (1 << 20), 1 << 20);
}

#[test]
fn acroform_defaults_round_trip_and_refuse_bad_quadding() {
    let doc = Document::open(with_form()).expect("opens");
    assert_eq!(
        doc.form_default_appearance().expect("da").as_deref(),
        Some("/Helv 10 Tf 0 g")
    );
    assert_eq!(doc.form_default_quadding().expect("q"), None);
    let mut edit = MutableDocument::new(Document::open(with_form()).expect("reopen"));
    edit.set_form_default_appearance(Some("/Helv 14 Tf 0 g"))
        .expect("set da");
    edit.set_form_default_quadding(Some(2)).expect("set q");
    assert!(edit.set_form_default_quadding(Some(3)).is_err());
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.form_default_appearance().expect("da").as_deref(),
        Some("/Helv 14 Tf 0 g")
    );
    assert_eq!(reopened.form_default_quadding().expect("q"), Some(2));
    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear.set_form_default_appearance(None).expect("clear da");
    clear.set_form_default_quadding(None).expect("clear q");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.form_default_appearance().expect("da"), None);
    assert_eq!(reopened.form_default_quadding().expect("q"), None);
}

#[test]
fn annotation_rect_differences_round_trip_and_refuse_malformed() {
    let doc = Document::open(with_annotations()).expect("opens");
    let initial = doc.page_annotation_rect_differences(0).expect("initial rd");
    assert_eq!(initial, vec![None, None]);
    let mut edit = MutableDocument::new(Document::open(with_annotations()).expect("reopen"));
    edit.set_page_annotation_rect_differences(0, 1, Some([1.0, 2.0, 3.0, 4.0]))
        .expect("set rd");
    assert!(
        edit.set_page_annotation_rect_differences(0, 1, Some([f64::NAN, 0.0, 0.0, 0.0]))
            .is_err()
    );
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_rect_differences(0).expect("rd"),
        vec![None, Some([1.0, 2.0, 3.0, 4.0])]
    );
    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_page_annotation_rect_differences(0, 1, None)
        .expect("clear rd");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(
        reopened.page_annotation_rect_differences(0).expect("rd"),
        vec![None, None]
    );
}

#[test]
fn free_text_details_round_trip_and_refuse_non_freetext() {
    let doc = Document::open(with_annotations()).expect("opens");
    let items = doc.free_text_annotations(0).expect("free text");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].contents.as_deref(), Some("Note"));
    assert_eq!(items[0].default_appearance, None);
    assert_eq!(items[0].quadding, 0);
    assert_eq!(items[0].intent, None);
    assert!(items[0].callout.is_empty());
    let mut edit = MutableDocument::new(Document::open(with_annotations()).expect("reopen"));
    let properties = FreeTextProperties {
        default_appearance: Some(String::from("/Helv 12 Tf 0 g")),
        quadding: Some(1),
        intent: Some(String::from("FreeTextCallout")),
        callout: vec![(10.0, 10.0), (60.0, 70.0)],
    };
    edit.set_free_text_annotation(0, 0, &properties)
        .expect("set free text");
    assert!(edit.set_free_text_annotation(0, 1, &properties).is_err());
    assert!(
        edit.set_free_text_annotation(
            0,
            0,
            &FreeTextProperties {
                quadding: Some(4),
                ..FreeTextProperties::default()
            }
        )
        .is_err()
    );
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].default_appearance.as_deref(),
        Some("/Helv 12 Tf 0 g")
    );
    assert_eq!(items[0].quadding, 1);
    assert_eq!(items[0].intent.as_deref(), Some("FreeTextCallout"));
    assert_eq!(items[0].callout, vec![(10.0, 10.0), (60.0, 70.0)]);
    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear
        .set_free_text_annotation(0, 0, &FreeTextProperties::default())
        .expect("clear free text");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let items = reopened.free_text_annotations(0).expect("free text");
    assert_eq!(items[0].default_appearance, None);
    assert_eq!(items[0].quadding, 0);
    assert_eq!(items[0].intent, None);
    assert!(items[0].callout.is_empty());
}
