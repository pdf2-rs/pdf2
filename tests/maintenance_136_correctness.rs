use pdf2::{Document, ObjectId};

fn pdf(objects: &[&str], root: u32) -> Vec<u8> {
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
            "trailer\n<< /Size {} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn linearization_resolves_indirect_entries() {
    let bytes = pdf(
        &[
            "<< /Linearized 5 0 R /L 6 0 R /O 7 0 R /E 8 0 R /N 9 0 R /T 10 0 R /H 11 0 R >>",
            "<< /Type /Catalog /Pages 3 0 R >>",
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 10 10] >>",
            "1",
            "4096",
            "4",
            "2048",
            "1",
            "3800",
            "[12 0 R 128]",
            "1024",
        ],
        2,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let linear = document
        .linearization()
        .expect("linearization")
        .expect("present");
    assert_eq!(linear.version, 1);
    assert_eq!(linear.file_length, Some(4096));
    assert_eq!(linear.first_page_object, Some(4));
    assert_eq!(linear.first_page_end, Some(2048));
    assert_eq!(linear.page_count, Some(1));
    assert_eq!(linear.main_xref_offset, Some(3800));
    assert_eq!(linear.hint_offset, Some(1024));
}

#[test]
fn widget_rect_resolves_indirect_numbers() {
    let bytes = pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
            "<< /Fields [5 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "<< /FT /Tx /T (name) /Subtype /Widget /Rect [6 0 R 7 0 R 8 0 R 9 0 R] >>",
            "1",
            "2",
            "30",
            "40",
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let fields = pdf2::fields(&document).expect("fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].widgets.len(), 1);
    assert_eq!(fields[0].widgets[0].rect.x0, 1.0);
    assert_eq!(fields[0].widgets[0].rect.y0, 2.0);
    assert_eq!(fields[0].widgets[0].rect.x1, 30.0);
    assert_eq!(fields[0].widgets[0].rect.y1, 40.0);
}

#[test]
fn embedded_files_and_named_destinations_resolve_indirect_entries() {
    let bytes = pdf(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Names 3 0 R >>",
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
            "<< /EmbeddedFiles 5 0 R /Dests 6 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "<< /Names [(readme) 7 0 R] >>",
            "<< /Names 8 0 R >>",
            "<< /F 9 0 R /Desc 10 0 R /EF << /F 11 0 R >> >>",
            "[(here) [4 0 R /Fit]]",
            "(embedded.txt)",
            "(the description)",
            "<< /Length 2 >>\nstream\nhi\nendstream",
        ],
        1,
    );
    let document = Document::open(&bytes[..]).expect("opens");
    let files = document.embedded_files().expect("embedded files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].filename.as_deref(), Some("embedded.txt"));
    assert_eq!(files[0].description.as_deref(), Some("the description"));
    assert_eq!(
        document.embedded_file_data(&files[0]).expect("bytes"),
        b"hi"
    );
    let destination = document
        .fragment_destination("https://example.test/#nameddest=here")
        .expect("destination")
        .expect("present");
    assert_eq!(destination.page, Some(0));
    assert_eq!(destination.page_ref, Some(ObjectId::new(4, 0)));
}
