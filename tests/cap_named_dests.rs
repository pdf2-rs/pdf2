use pdf2::{Document, Error};
use std::fmt::Write as _;

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in &offsets {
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

#[test]
fn direct_dests_dictionary_is_capped() {
    let mut dests = String::from("<< ");
    for index in 0..4097 {
        let _ = write!(dests, "/k{index} [3 0 R /Fit] ");
    }
    dests.push_str(">>");
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R /Dests {dests} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_string(),
    ];
    let document = Document::open(pdf(&objects)).expect("opens");
    assert!(matches!(
        document.named_destinations(),
        Err(Error::TooMany {
            what: "/Dests entries",
            limit: 4096
        })
    ));
}
