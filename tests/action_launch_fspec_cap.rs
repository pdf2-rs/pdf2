//! Bounds on a `/Launch` action `/F` file-specification dictionary
//! (§12.6.4.6, Table 207).

use pdf2::{Document, Error, LaunchActionDetail};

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

fn oversized_filespec() -> String {
    let mut dict = String::from("<< /Type /Filespec /UF (huge.pdf)");
    for index in 0..=4096 {
        dict.push_str(&format!(" /K{index} 0"));
    }
    dict.push_str(" >>");
    dict
}

#[test]
fn rejects_file_spec_dictionary_above_entry_cap() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Launch /F 4 0 R >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        oversized_filespec(),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert_eq!(
        doc.open_action_launch_action(),
        Err(Error::TooMany {
            what: "a /Launch action file specification dictionary's entries",
            limit: 4096,
        })
    );
}

#[test]
fn accepts_normal_file_spec_dictionary_and_string() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Launch /F << /Type /Filespec /F (fallback.exe) /UF (preferred.exe) >> >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /F (plain.pdf) >> >>".to_owned(),
    ]);
    let doc = Document::open(&pdf[..]).expect("opens");
    assert_eq!(
        doc.open_action_launch_action().expect("reads open action"),
        Some(LaunchActionDetail {
            file: "preferred.exe".to_owned(),
            new_window: false,
        })
    );
    let actions = doc
        .page_annotation_launch_actions(0)
        .expect("reads launch actions");
    assert_eq!(
        actions,
        vec![Some(LaunchActionDetail {
            file: "plain.pdf".to_owned(),
            new_window: false,
        })]
    );
}
