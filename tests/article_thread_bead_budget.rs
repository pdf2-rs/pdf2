//! Shared bead rings cannot multiply beyond the aggregate article-thread budget.

use pdf2::{Document, Error};

fn pdf(threads: &str, bead_count: usize) -> Vec<u8> {
    // Objects: 1 catalog, 2 pages, 3 page, 4 thread, 5..=4+bead_count beads.
    let first_bead = 5;
    let last_bead = first_bead + bead_count - 1;
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /Threads {threads} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        format!("<< /F {first_bead} 0 R >>"),
    ];
    for number in first_bead..=last_bead {
        let next = if number == last_bead {
            first_bead
        } else {
            number + 1
        };
        objects.push(format!(
            "<< /Type /Bead /P 3 0 R /R [0 0 1 1] /N {next} 0 R >>"
        ));
    }
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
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

#[test]
fn shared_bead_rings_are_bounded_by_the_aggregate_budget() {
    let document = Document::open(pdf("[4 0 R 4 0 R]", 4095)).expect("opens");
    let error = document.article_threads().expect_err("aggregate budget");
    assert!(
        matches!(
            error,
            Error::TooMany {
                what: "article thread beads",
                limit: 4096
            }
        ),
        "{error:?}"
    );
}
