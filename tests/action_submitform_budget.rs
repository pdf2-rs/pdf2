//! Shared aggregate budget for page `/SubmitForm` annotation actions (§12.7.6.2).

use pdf2::{ACTION_AGGREGATE_MAX_ENTRIES, Document, Error};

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

fn page_with_links(fields_per_link: usize, links: usize) -> Vec<u8> {
    let fields = format!(
        "[{}]",
        vec!["(Durham)".to_owned(); fields_per_link].join(" ")
    );
    let annots = (0..links)
        .map(|link| {
            format!(
                "<< /Type /Annot /Subtype /Link /Rect [0 {link} 10 {}] /A << /S /SubmitForm /F (https://example.test/submit) /Fields {fields} /Flags 4 >> >>",
                link + 1
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{annots}] >>"),
    ])
}

#[test]
fn reads_submit_form_fields_across_links() {
    let bytes = page_with_links(3, 2);
    let document = Document::open(&bytes[..]).expect("opens");
    let actions = document
        .page_annotation_submit_form_actions(0)
        .expect("within budget");
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].as_ref().expect("link").fields.len(), 3);
    assert_eq!(actions[1].as_ref().expect("link").fields.len(), 3);
}

#[test]
fn aggregate_submit_form_fields_across_links_are_bounded() {
    let per_link = 4096;
    let links = ACTION_AGGREGATE_MAX_ENTRIES / per_link;
    assert_eq!(ACTION_AGGREGATE_MAX_ENTRIES % per_link, 0);
    let at_limit = page_with_links(per_link, links);
    let document = Document::open(&at_limit[..]).expect("opens");
    document
        .page_annotation_submit_form_actions(0)
        .expect("exactly at limit");
    assert_eq!(
        document
            .page_annotation_submit_form_actions(0)
            .expect("at limit")
            .len(),
        links
    );

    let over_limit = page_with_links(per_link, links + 1);
    let document = Document::open(&over_limit[..]).expect("opens");
    let error = document
        .page_annotation_submit_form_actions(0)
        .expect_err("over aggregate budget");
    assert!(
        matches!(
            error,
            Error::TooMany {
                limit: ACTION_AGGREGATE_MAX_ENTRIES,
                ..
            }
        ),
        "{error:?}"
    );
}
