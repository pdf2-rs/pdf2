use pdf2::{DestinationKind, Document, LinkAction};

fn pdf_with_trailer(objects: &[&str], trailer_keys: &str) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} {trailer_keys} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn indirect_named_destination_arrays_resolve_for_links_and_outlines() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /Names << /Dests 10 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [6 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Annot /Subtype /Link /Rect [1 1 20 20] /A << /S /GoTo /D (chapter.1) >> >>",
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>",
        "<< /Title (Chapter) /Parent 7 0 R /A << /S /GoTo /D (chapter.1) >> >>",
        "[5 0 R /XYZ 0 700 null]",
        "<< /Names [(chapter.1) 9 0 R] >>",
    ];
    let document = Document::open(pdf_with_trailer(&objects, "/Root 1 0 R")).expect("opens");
    let page = document.page(0).expect("page");
    let links = document.links_on(&page).expect("links");
    match &links[0].action {
        LinkAction::GoTo(destination) => {
            assert_eq!(destination.page, Some(2));
            assert_eq!(destination.kind, DestinationKind::Xyz);
        }
        other => panic!("expected GoTo, got {other:?}"),
    }
    let outlines = document.outlines().expect("outlines");
    let destination = outlines[0].destination.as_ref().expect("outline dest");
    assert_eq!(destination.page, Some(2));
    let named = document.named_destinations().expect("named");
    assert_eq!(named[0].destination.page, Some(2));
}
