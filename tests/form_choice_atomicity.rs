//! Refused form writes leave the overlay exactly as it was.

use pdf2::{Document, MutableDocument, ObjectId};

fn pdf(objects: &[&str]) -> Vec<u8> {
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

const FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

#[test]
fn a_direct_acroform_choice_refusal_leaves_the_overlay_unchanged() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DR << /Font << /Helv 5 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /T (Choice) /FT /Ch /Ff 131072 /V () \
         /Opt [[(alpha) (Alpha display)] (Beta)] /DA (/Helv 12 Tf 0 g) >>",
        FONT,
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let before_save = edit.save_incremental().expect("baseline save");
    let before_next = edit.next_object();
    let error = edit
        .set_choice("Choice", &["alpha"])
        .expect_err("direct /AcroForm cannot be written");
    assert!(error.to_string().contains("AcroForm"), "{error}");
    assert!(edit.changes().is_empty(), "refusal wrote no object");
    assert!(edit.deleted().is_empty());
    assert_eq!(edit.next_object(), before_next, "no object number consumed");
    assert_eq!(
        edit.save_incremental().expect("save after refusal"),
        before_save,
        "save_incremental is unchanged"
    );
}

#[test]
fn a_direct_acroform_choice_with_widget_need_appearances_is_atomic() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] \
         /DR << /Font << /Helv 6 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /Annot /Subtype /Widget /T (Choice) /FT /Ch /Ff 131072 /V () \
         /Opt [[(alpha) (Alpha display)] (Beta)] /Rect [20 10 180 30] \
         /DA (/Helv 12 Tf 0 g) >>",
        FONT,
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let before_save = edit.save_incremental().expect("baseline save");
    let before_next = edit.next_object();
    let error = edit
        .set_choice_with_need_appearances("Choice", &["alpha"], Some(true))
        .expect_err("direct /AcroForm cannot set NeedAppearances");
    assert!(error.to_string().contains("AcroForm"), "{error}");
    assert!(edit.changes().is_empty(), "refusal wrote no /V, /I or ACRO");
    assert!(edit.deleted().is_empty());
    assert_eq!(edit.next_object(), before_next);
    assert_eq!(
        edit.save_incremental().expect("save after refusal"),
        before_save
    );
}

#[test]
fn a_direct_acroform_text_late_failure_leaves_the_overlay_unchanged() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DR << /Font << /Helv 5 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /T (Name) /FT /Tx /V () /DA (/Helv 12 Tf 0 g) >>",
        FONT,
    ]);
    let mut edit = MutableDocument::new(Document::open(bytes).expect("opens"));
    let before_save = edit.save_incremental().expect("baseline save");
    let before_next = edit.next_object();
    let error = edit
        .set_text("Name", "Ada", None)
        .expect_err("direct /AcroForm cannot set NeedAppearances");
    assert!(error.to_string().contains("AcroForm"), "{error}");
    assert!(edit.changes().is_empty(), "refusal wrote no /V or ACRO");
    assert!(edit.deleted().is_empty());
    assert_eq!(edit.next_object(), before_next);
    assert_eq!(
        edit.save_incremental().expect("save after refusal"),
        before_save
    );
}

#[test]
fn a_second_widget_failure_leaves_no_half_appearances() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R] >>",
        "<< /T (Pick) /FT /Ch /Ff 131072 /V () \
         /Opt [[(alpha) (Alpha display)] (Beta)] /DA (/Helv 12 Tf 0 g) \
         /Kids [5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /Rect [10 10 90 30] >>",
        "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /Rect [10 40 90 60] \
         /MK 99 0 R >>",
        "<< /Fields [4 0 R] /DR << /Font << /Helv 8 0 R >> >> >>",
        FONT,
    ]);
    let document = Document::open(bytes).expect("opens");
    let mut edit = MutableDocument::new(document);
    let before_save = edit.save_incremental().expect("baseline save");
    let before_next = edit.next_object();
    let error = edit
        .set_choice("Pick", &["alpha"])
        .expect_err("the second widget's /MK cannot resolve");
    assert!(error.to_string().contains("cross-reference"), "{error}");
    assert!(
        edit.changes().is_empty(),
        "first widget got no half-appearance"
    );
    assert!(edit.deleted().is_empty());
    assert_eq!(
        edit.next_object(),
        before_next,
        "no stream stayed allocated"
    );
    let first = edit
        .get_object(ObjectId::new(5, 0))
        .expect("first widget")
        .as_dict()
        .cloned()
        .expect("dictionary");
    assert!(first.get(b"AP").is_none(), "first widget /AP untouched");
    assert_eq!(
        edit.save_incremental().expect("save after refusal"),
        before_save
    );
}
