//! Regression tests for form filling, generated appearances, and flattening.

use pdf2::{Document, FieldValue, MutableDocument, Object};

const FORMS_FILL: &[u8] = include_bytes!("fixtures/forms-fill.pdf");

#[derive(Default)]
struct Pdf {
    objects: Vec<String>,
}

impl Pdf {
    fn obj(&mut self, body: impl Into<String>) -> u32 {
        self.objects.push(body.into());
        self.objects.len() as u32
    }

    fn stream(&mut self, dict: &str, content: &str) -> u32 {
        self.obj(format!(
            "<< {dict} /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ))
    }

    fn finish(self) -> Vec<u8> {
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::with_capacity(self.objects.len());
        for (index, body) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                self.objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

fn appearance_content(document: &Document, field: &pdf2::Field) -> String {
    let ap = field.widgets[0]
        .dict
        .get(b"AP")
        .and_then(Object::as_dict)
        .expect("/AP");
    let Some(Object::Reference(id)) = ap.get(b"N") else {
        panic!("expected indirect appearance stream");
    };
    let Object::Stream(stream) = document.get_object(*id).expect("stream") else {
        panic!("expected appearance stream");
    };
    String::from_utf8_lossy(stream.data()).into_owned()
}

fn text_field_pdf(field: &str) -> Vec<u8> {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Annots [5 0 R] >>",
    );
    pdf.stream("", "");
    pdf.obj(field);
    pdf.obj("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    pdf.obj("<< /Fields [5 0 R] /DR << /Font << /Helv 6 0 R >> >> >>");
    pdf.finish()
}

#[test]
fn read_only_fields_refuse_text_and_button_fills() {
    let mut edit = MutableDocument::new(Document::open(FORMS_FILL).expect("opens"));
    edit.set_field_read_only("Name.First", true)
        .expect("text read-only");
    edit.set_field_read_only("Agree", true)
        .expect("button read-only");
    let text = edit
        .set_text("Name.First", "Ada", None)
        .expect_err("read-only text field");
    assert!(text.to_string().contains("Name.First"), "{text}");
    let button = edit
        .set_button("Agree", "On")
        .expect_err("read-only button field");
    assert!(button.to_string().contains("Agree"), "{button}");
    let saved = edit.save_incremental().expect("save");
    let document = Document::open(saved).expect("reopen");
    let text = pdf2::field(&document, "Name.First")
        .expect("lookup")
        .expect("Name.First");
    assert_eq!(text.value, Some(FieldValue::Text(String::new())));
    let button = pdf2::field(&document, "Agree")
        .expect("lookup")
        .expect("Agree");
    assert_eq!(button.value, Some(FieldValue::Name("Off".into())));
    assert_eq!(
        button.widgets[0].dict.get(b"AS").and_then(Object::as_name),
        None,
        "refused fill leaves /AS untouched"
    );
}

#[test]
fn set_text_on_a_choice_updates_or_clears_its_selection_index() {
    let mut edit = MutableDocument::new(Document::open(FORMS_FILL).expect("opens"));
    edit.set_choice("Choice", &["Beta"]).expect("select Beta");
    edit.set_text("Choice", "alpha", None)
        .expect("set_text alpha");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let choice = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(choice.value, Some(FieldValue::Text("alpha".into())));
    assert_eq!(choice.selected_indices(&document).expect("indices"), [0]);

    let mut edit = MutableDocument::new(Document::open(FORMS_FILL).expect("opens"));
    edit.set_field_editable("Choice", true).expect("editable");
    edit.set_choice("Choice", &["alpha"]).expect("select alpha");
    edit.set_text("Choice", "custom", None)
        .expect("custom value");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let choice = pdf2::field(&document, "Choice")
        .expect("lookup")
        .expect("Choice");
    assert_eq!(choice.value, Some(FieldValue::Text("custom".into())));
    assert!(
        choice
            .selected_indices(&document)
            .expect("indices")
            .is_empty(),
        "a custom editable value matches no /Opt index"
    );
}

#[test]
fn a_choice_field_with_widget_kids_keeps_its_value_on_the_field() {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R /AcroForm 6 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>");
    pdf.obj("<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [10 10 90 30] >>");
    pdf.obj(
        "<< /T (Group) /FT /Ch /Ff 2097152 /Opt [(a) (b)] /V [(a) (b)] \
         /Kids [4 0 R] >>",
    );
    pdf.obj("<< /Fields [5 0 R] >>");
    let document = Document::open(pdf.finish()).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1, "the widget kid is not a second field");
    let field = &fields[0];
    assert_eq!(field.name, "Group");
    assert_eq!(field.widgets.len(), 1);
    assert_eq!(field.widgets[0].id.map(|id| id.number), Some(4));
    assert_eq!(
        field.ids.first().map(|id| id.number),
        Some(5),
        "the field dictionary, not the widget kid, owns /V"
    );
    assert_eq!(field.choice_values(&document).expect("values"), ["a", "b"]);
    assert_eq!(field.value, Some(FieldValue::Text("a".into())));

    let mut edit = MutableDocument::new(document);
    edit.set_choice("Group", &["b"]).expect("select b");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&reopened, "Group")
        .expect("lookup")
        .expect("Group");
    assert_eq!(field.value, Some(FieldValue::Text("b".into())));
    let field_dict = reopened
        .get_object(pdf2::ObjectId::new(5, 0))
        .expect("field");
    assert!(
        field_dict
            .as_dict()
            .is_some_and(|dict| dict.get(b"V").is_some()),
        "/V is written on the field dictionary"
    );
}

#[test]
fn a_radio_fill_clears_the_other_widgets_off_state() {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R /AcroForm 9 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>");
    pdf.obj(
        "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [10 10 30 30] \
         /AS /A /AP << /N << /A 7 0 R /Off 8 0 R >> >> >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [40 10 60 30] \
         /AS /Off /AP << /N << /B 7 0 R /Off 8 0 R >> >> >>",
    );
    pdf.obj("<< /T (Radio) /FT /Btn /Ff 49152 /V /A /Kids [4 0 R 5 0 R] >>");
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 20 20]",
        "0 1 0 rg 0 0 20 20 re f",
    );
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 20 20]",
        "0.5 0.5 0.5 rg 0 0 20 20 re f",
    );
    pdf.obj("<< /Fields [6 0 R] >>");
    let document = Document::open(pdf.finish()).expect("opens");
    let mut edit = MutableDocument::new(document);
    edit.set_button("Radio", "B").expect("select B");
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&reopened, "Radio")
        .expect("lookup")
        .expect("Radio");
    assert_eq!(field.value, Some(FieldValue::Name("B".into())));
    assert_eq!(field.widgets.len(), 2);
    assert_eq!(
        field.widgets[0].dict.get(b"AS").and_then(Object::as_name),
        Some(b"Off".as_slice()),
        "the previously selected widget is cleared to /Off"
    );
    assert_eq!(
        field.widgets[1].dict.get(b"AS").and_then(Object::as_name),
        Some(b"B".as_slice()),
        "the selected widget shows the chosen state"
    );
}

#[test]
fn auto_size_da_keeps_colour_and_crlf_lines_are_stripped() {
    let bytes = text_field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Name) /FT /Tx /Ff 4096 \
         /V () /Rect [20 100 180 200] /DA (/Helv 0 Tf 0 0 1 rg) >>",
    );
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_text("Name", "Line one\r\nLine two", None)
        .expect("fill multiline");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Name")
        .expect("lookup")
        .expect("Name");
    let content = appearance_content(&document, &field);
    assert!(
        content.contains("/Helv 18.00 Tf 0 0 1 rg"),
        "auto-size keeps the DA colour/operators: {content}"
    );
    assert!(!content.contains(" 0 Tf"), "{content}");
    assert!(content.contains("(Line one) Tj"), "{content}");
    assert!(content.contains("(Line two) Tj"), "{content}");
    assert!(!content.contains('\r'), "{content:?}");
}

#[test]
fn a_password_field_appearance_masks_its_value() {
    let bytes = text_field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Secret) /FT /Tx /Ff 8192 \
         /V () /Rect [20 100 180 130] /DA (/Helv 12 Tf 0 g) >>",
    );
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_text("Secret", "hunter2", None)
        .expect("fill password");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Secret")
        .expect("lookup")
        .expect("Secret");
    assert_eq!(field.value, Some(FieldValue::Text("hunter2".into())));
    let content = appearance_content(&document, &field);
    assert!(content.contains("(*******) Tj"), "{content}");
    assert!(!content.contains("hunter2"), "{content}");
}

#[test]
fn flatten_prunes_a_field_linked_to_a_flattened_widget() {
    let mut pdf = Pdf::default();
    pdf.obj("<< /Type /Catalog /Pages 2 0 R /AcroForm 10 0 R >>");
    pdf.obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    pdf.obj(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 9 0 R \
         /Annots [4 0 R 6 0 R] >>",
    );
    pdf.obj(
        "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [10 10 40 40] \
         /F 4 /AP << /N 8 0 R >> >>",
    );
    pdf.obj("<< /T (Group) /FT /Tx /Kids [4 0 R] >>");
    pdf.obj(
        "<< /Type /Annot /Subtype /Widget /Parent 7 0 R /Rect [50 50 80 80] \
         /F 4 /AP << /N 8 0 R >> >>",
    );
    pdf.obj("<< /T (Other) /FT /Tx /Widget 6 0 R >>");
    pdf.stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 30 30]",
        "1 0 0 rg 0 0 30 30 re f",
    );
    pdf.stream("", "");
    pdf.obj("<< /Fields [5 0 R 7 0 R] >>");
    let document = Document::open(pdf.finish()).expect("opens");
    let mut edit = MutableDocument::new(document);
    assert_eq!(edit.flatten_page_annotations(0).expect("flatten"), 2);
    let reopened = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let acro = reopened
        .get_object(pdf2::ObjectId::new(10, 0))
        .expect("AcroForm")
        .as_dict()
        .cloned()
        .expect("dict");
    let fields = acro
        .get(b"Fields")
        .and_then(Object::as_array)
        .expect("Fields");
    assert!(
        fields.is_empty(),
        "fields whose only widget was flattened are pruned: {fields:?}"
    );
}

#[test]
fn a_multiline_appearance_splits_on_bare_carriage_return() {
    let bytes = text_field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Address) /FT /Tx /Ff 4096 \
         /V () /Rect [20 100 180 200] /DA (/Helv 12 Tf 0 g) >>",
    );
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_text("Address", "Line one\rLine two", None)
        .expect("fill multiline");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Address")
        .expect("lookup")
        .expect("Address");
    let content = appearance_content(&document, &field);
    assert!(content.contains("(Line one) Tj"), "{content}");
    assert!(content.contains("(Line two) Tj"), "{content}");
    assert!(!content.contains('\r'), "{content:?}");
}

#[test]
fn a_short_multiline_appearance_still_places_its_first_line() {
    let bytes = text_field_pdf(
        "<< /Type /Annot /Subtype /Widget /T (Note) /FT /Tx /Ff 4096 \
         /V () /Rect [20 100 180 110] /DA (/Helv 12 Tf 0 g) >>",
    );
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    edit.set_text("Note", "Ada", None).expect("fill multiline");
    let document = Document::open(edit.save_incremental().expect("save")).expect("reopen");
    let field = pdf2::field(&document, "Note")
        .expect("lookup")
        .expect("Note");
    let content = appearance_content(&document, &field);
    assert!(
        content.contains("(Ada) Tj"),
        "a widget shorter than its font still emits the first line: {content}"
    );
}
