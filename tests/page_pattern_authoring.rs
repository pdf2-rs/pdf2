//! Page `/Resources /Pattern` authoring: validation, round-trip and
//! preservation of unrelated resources and entries.

use pdf2::{Dictionary, Document, MutableDocument, Object, ObjectId, PatternResourceDetail, Rect};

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

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn one_page(resources: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << {resources} >> >>"
        ),
    ])
}

fn tiling(name: &str, stream: Option<&[u8]>) -> PatternResourceDetail {
    PatternResourceDetail {
        name: name.into(),
        object: None,
        pattern_type: 1,
        paint_type: Some(1),
        tiling_type: Some(2),
        bbox: Some(Rect::new(0.0, 0.0, 12.0, 24.0)),
        x_step: Some(12.0),
        y_step: Some(-24.0),
        resources: Some(Dictionary::from(vec![(
            b"ProcSet".to_vec(),
            Object::Array(vec![Object::name("PDF")]),
        )])),
        matrix: Some([1.0, 0.0, 0.0, 1.0, 2.0, 3.0]),
        shading: None,
        shading_object: None,
        ext_gstate: None,
        stream: stream.map(|bytes| bytes.to_vec()),
    }
}

fn shading(name: &str) -> PatternResourceDetail {
    PatternResourceDetail {
        name: name.into(),
        object: None,
        pattern_type: 2,
        paint_type: None,
        tiling_type: None,
        bbox: None,
        x_step: None,
        y_step: None,
        resources: None,
        matrix: Some([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]),
        shading: Some(Object::Dictionary(Dictionary::from(vec![
            (b"ShadingType".to_vec(), Object::Integer(2)),
            (b"ColorSpace".to_vec(), Object::name("DeviceRGB")),
            (
                b"Coords".to_vec(),
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(10),
                    Object::Integer(0),
                ]),
            ),
        ]))),
        shading_object: None,
        ext_gstate: Some(Dictionary::from(vec![(b"CA".to_vec(), Object::Real(0.5))])),
        stream: None,
    }
}

fn pattern_map(doc: &Document, page_index: usize) -> Option<Dictionary> {
    let resources = doc.page(page_index).expect("page").resources?;
    match resources.get(b"Pattern")? {
        Object::Dictionary(map) => Some(map.clone()),
        Object::Reference(id) => doc.get_object(*id).expect("map").as_dict().cloned(),
        _ => None,
    }
}

#[test]
fn set_update_clear_round_trips_and_preserves_other_resources() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources 5 0 R /CustomKey (keep0) >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources 5 0 R /CustomKey (keep1) >>"
            .into(),
        "<< /Pattern << /Keep << /PatternType 2 /Shading 6 0 R >> >> \
         /Font << /F1 7 0 R >> /ProcSet [/PDF] >>"
            .into(),
        "<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 1 0] >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ]));
    let keep = pattern_map(&doc, 0).expect("map").get(b"Keep").cloned();
    let mut edit = MutableDocument::new(doc);
    let tile = tiling("Tile", Some(b"0 0 10 10 re f"));
    edit.set_page_pattern_resource(0, "Tile", &tile)
        .expect("sets tiling");
    let shade = shading("Shade");
    edit.set_page_pattern_resource(0, "Shade", &shade)
        .expect("sets shading");
    let saved = open(&edit.save_incremental().expect("saves"));

    let patterns = saved.page_pattern_resources(0).expect("reads patterns");
    assert_eq!(patterns.len(), 3);
    let read_tile = patterns.iter().find(|p| p.name == "Tile").expect("tile");
    assert_eq!(read_tile.pattern_type, 1);
    assert_eq!(read_tile.paint_type, Some(1));
    assert_eq!(read_tile.tiling_type, Some(2));
    let bbox = read_tile.bbox.expect("bbox");
    assert_eq!((bbox.x0, bbox.y0, bbox.x1, bbox.y1), (0.0, 0.0, 12.0, 24.0));
    assert_eq!(read_tile.x_step, Some(12.0));
    assert_eq!(read_tile.y_step, Some(-24.0));
    assert_eq!(read_tile.matrix, Some([1.0, 0.0, 0.0, 1.0, 2.0, 3.0]));
    assert_eq!(read_tile.resources, tile.resources);
    assert_eq!(read_tile.stream.as_deref(), Some(&b"0 0 10 10 re f"[..]));

    let read_shade = patterns.iter().find(|p| p.name == "Shade").expect("shade");
    assert_eq!(read_shade.pattern_type, 2);
    assert_eq!(read_shade.matrix, Some([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]));
    assert_eq!(read_shade.shading, shade.shading);
    assert_eq!(read_shade.ext_gstate, shade.ext_gstate);

    let map = pattern_map(&saved, 0).expect("map");
    assert_eq!(map.get(b"Keep").cloned(), keep);
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"Font").is_some());
    assert!(resources.get(b"ProcSet").is_some());
    let page = saved.page(0).expect("page");
    assert!(
        saved
            .get_object(page.id.expect("indirect page"))
            .expect("page object")
            .as_dict()
            .expect("dict")
            .get(b"CustomKey")
            .is_some()
    );
    assert_eq!(
        pattern_map(&saved, 1)
            .expect("shared map untouched")
            .get(b"Tile"),
        None
    );
    assert!(saved.page(1).expect("page 1").resources.is_some());

    let mut edit = MutableDocument::new(saved);
    edit.set_page_pattern_resource(0, "Tile", &tiling("Tile", Some(b"0 0 m")))
        .expect("updates tiling");
    let saved = open(&edit.save_incremental().expect("saves"));
    let read_tile = saved
        .page_pattern_resources(0)
        .expect("reads")
        .into_iter()
        .find(|p| p.name == "Tile")
        .expect("tile");
    assert_eq!(read_tile.stream.as_deref(), Some(&b"0 0 m"[..]));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_pattern_resource(0, "Tile")
        .expect("clears tile");
    let cleared = edit.save_incremental().expect("saves");
    let saved = open(&cleared);
    let map = pattern_map(&saved, 0).expect("map");
    assert!(map.get(b"Tile").is_none());
    assert!(map.get(b"Shade").is_some());
    assert_eq!(map.get(b"Keep").cloned(), keep);

    let mut edit = MutableDocument::new(open(&cleared));
    edit.clear_page_pattern_resource(0, "Tile")
        .expect("idempotent clear");
    assert!(edit.changes().is_empty());

    let mut edit = MutableDocument::new(open(&cleared));
    edit.clear_page_pattern_resource(0, "Shade")
        .expect("clears shade");
    edit.clear_page_pattern_resource(0, "Keep")
        .expect("clears keep");
    let saved = open(&edit.save_incremental().expect("saves"));
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"Pattern").is_none());
    assert!(resources.get(b"Font").is_some());
}

#[test]
fn creates_missing_resources_and_accepts_existing_shading_reference() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 1 0] >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    let mut shade = shading("Shade");
    shade.shading = Some(Object::Reference(ObjectId::new(4, 0)));
    edit.set_page_pattern_resource(0, "Shade", &shade)
        .expect("creates resources");
    let saved = open(&edit.save_incremental().expect("saves"));
    let patterns = saved.page_pattern_resources(0).expect("reads");
    assert_eq!(patterns.len(), 1);
    assert_eq!(patterns[0].shading_object, Some(ObjectId::new(4, 0)));
    assert!(matches!(patterns[0].shading, Some(Object::Dictionary(_))));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_pattern_resource(0, "Shade")
        .expect("clears last");
    let saved = open(&edit.save_incremental().expect("saves"));
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(!resources.contains_key(b"Pattern"));
}

#[test]
fn refuses_invalid_payloads_caps_and_malformed_existing_entries() {
    let good = tiling("Tile", None);
    let mut zero_step = good.clone();
    zero_step.x_step = Some(0.0);
    let mut bad_matrix = good.clone();
    bad_matrix.matrix = Some([f64::NAN, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let mut bad_bbox = good.clone();
    bad_bbox.bbox = Some(Rect {
        x0: f64::INFINITY,
        y0: 0.0,
        x1: 1.0,
        y1: 1.0,
    });
    let mut bad_paint = good.clone();
    bad_paint.paint_type = Some(3);
    let mut bad_tiling = good.clone();
    bad_tiling.tiling_type = Some(0);
    let mut bad_type = good.clone();
    bad_type.pattern_type = 3;
    let mut missing_shading = shading("Shade");
    missing_shading.shading = None;
    let mut missing_shading_ref = shading("Shade");
    missing_shading_ref.shading = Some(Object::Reference(ObjectId::new(99, 0)));
    let invalid = [
        ("zero step", zero_step),
        ("nan matrix", bad_matrix),
        ("infinite bbox", bad_bbox),
        ("paint type", bad_paint),
        ("tiling type", bad_tiling),
        ("pattern type", bad_type),
        ("missing shading", missing_shading),
        ("missing shading reference", missing_shading_ref),
    ];
    for (what, detail) in invalid {
        let doc = open(&one_page(""));
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_pattern_resource(0, "P", &detail).is_err(),
            "{what}"
        );
        assert!(edit.changes().is_empty(), "{what}");
    }

    let malformed = [
        "/Pattern 42",
        "/Pattern << /P 42 >>",
        "/Pattern << /P << /PatternType 2 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 0 /YStep 1 >> >>",
    ];
    for resources in malformed {
        let doc = open(&one_page(resources));
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_pattern_resource(0, "P", &good).is_err(),
            "{resources}"
        );
        assert!(
            edit.clear_page_pattern_resource(0, "P").is_err(),
            "{resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
    }

    let existing = open(&one_page(
        "/Pattern << /P << /PatternType 2 /Shading << >> >> >>",
    ));
    let mut edit = MutableDocument::new(existing);
    edit.set_page_pattern_resource(0, "P", &shading("P"))
        .expect("updates an existing name");
    assert!(!edit.changes().is_empty());

    let full = (0..4096)
        .map(|index| format!("/P{index} << /PatternType 2 /Shading << >> >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut edit = MutableDocument::new(open(&one_page(&format!("/Pattern << {full} >>"))));
    assert!(
        edit.set_page_pattern_resource(0, "New", &shading("New"))
            .is_err()
    );
    assert!(edit.changes().is_empty());

    let mut edit = MutableDocument::new(open(&one_page("")));
    assert!(edit.set_page_pattern_resource(1, "P", &good).is_err());
    assert!(edit.clear_page_pattern_resource(1, "P").is_err());
    assert!(edit.clear_page_pattern_resource(0, "P").is_ok());
    assert!(edit.changes().is_empty());

    let long = "x".repeat(4097);
    let mut edit = MutableDocument::new(open(&one_page("")));
    assert!(edit.set_page_pattern_resource(0, &long, &good).is_err());
    assert!(edit.clear_page_pattern_resource(0, &long).is_err());
}
