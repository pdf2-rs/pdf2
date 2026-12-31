//! Point data `/XPTS` direct array lengths are checked before resolving.

use pdf2::{Document, Error, MAX_POINT_DATA_POINTS, PointData};

fn pdf(objects: &[String]) -> Vec<u8> {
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

fn point_data_pdf(pt_data: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /VP [<< /Type /Viewport /BBox [0 0 10 10] /PtData {pt_data} >>] >>"
        ),
    ])
}

fn open_viewport(objects: &[String]) -> Document {
    Document::open(pdf(objects)).expect("document opens")
}

#[test]
fn oversized_direct_xpts_is_refused_before_resolving_entries() {
    let entries = "99 0 R ".repeat(MAX_POINT_DATA_POINTS + 1);
    let document = Document::open(point_data_pdf(&format!(
        "<< /Type /PtData /Names [/LAT /LON /ALT] /XPTS [{entries}] >>"
    )))
    .expect("document opens");
    assert!(matches!(
        document.page_viewport_point_data(0, 0),
        Err(Error::TooMany {
            what: "point data /XPTS entries",
            limit: MAX_POINT_DATA_POINTS,
        })
    ));
}

#[test]
fn oversized_direct_point_array_is_refused_before_resolving_entries() {
    let entries = "99 0 R ".repeat(MAX_POINT_DATA_POINTS + 1);
    let document = Document::open(point_data_pdf(&format!(
        "<< /Type /PtData /Names [/LAT /LON /ALT] /XPTS [[{entries}]] >>"
    )))
    .expect("document opens");
    assert!(matches!(
        document.page_viewport_point_data(0, 0),
        Err(Error::Malformed { what, .. })
            if what == "a point data /XPTS entry must be an array of three numbers"
    ));
}

#[test]
fn indirect_xpts_points_and_coordinates_are_read() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /VP [<< /Type /Viewport /BBox [0 0 10 10] /PtData 4 0 R >>] >>"
            .into(),
        "<< /Type /PtData /Subtype /Cloud /Names [/LAT /LON /ALT] /XPTS 5 0 R >>".into(),
        "[6 0 R 7 0 R]".into(),
        "[8 0 R 9 0 R 10 0 R]".into(),
        "[51.5 -0.12 15]".into(),
        "51.5".into(),
        "-0.12".into(),
        "15".into(),
    ];
    let document = open_viewport(&objects);
    assert_eq!(
        document.page_viewport_point_data(0, 0).expect("reads"),
        Some(PointData {
            subtype: Some("Cloud".into()),
            names: vec!["LAT".into(), "LON".into(), "ALT".into()],
            xpts: vec![[51.5, -0.12, 15.0], [51.5, -0.12, 15.0]],
        })
    );
}

#[test]
fn direct_xpts_points_and_coordinates_are_read() {
    let document = Document::open(point_data_pdf(
        "<< /Type /PtData /Names [/LAT /LON /ALT] /XPTS [[51.5 -0.12 15]] >>",
    ))
    .expect("document opens");
    assert_eq!(
        document.page_viewport_point_data(0, 0).expect("reads"),
        Some(PointData {
            subtype: None,
            names: vec!["LAT".into(), "LON".into(), "ALT".into()],
            xpts: vec![[51.5, -0.12, 15.0]],
        })
    );
}
