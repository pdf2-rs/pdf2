//! Page `/Resources /Pattern` tiling and shading pattern resource details:
//! reading, validation and bounds.

use pdf2::{Dictionary, Document, Object, ObjectId, PatternResourceDetail};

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

fn entry<'a>(patterns: &'a [PatternResourceDetail], name: &str) -> &'a PatternResourceDetail {
    patterns
        .iter()
        .find(|pattern| pattern.name == name)
        .expect("named pattern")
}

#[test]
fn reads_tiling_and_shading_patterns_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Pattern 6 0 R /ProcSet [/PDF] >>".into(),
        "<< /Tile 7 0 R /Shade << /PatternType 2 /Shading 13 0 R \
         /Matrix 11 0 R /ExtGState 14 0 R >> /Null 15 0 R \
         /Plain << /Type /Pattern /PatternType 1 /PaintType 2 /TilingType 3 \
         /BBox [0 0 10 20] /XStep 15.5 /YStep -5 /Matrix [1 0 0 1 2 3] >> >>"
            .into(),
        "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox 8 0 R \
         /XStep 9 0 R /YStep 10 0 R /Matrix 11 0 R /Resources 12 0 R \
         /Length 5 >>\nstream\n0 0 m\nendstream"
            .into(),
        "[0 0 100 50]".into(),
        "12".into(),
        "-5".into(),
        "[1 0 0 1 5 7]".into(),
        "<< /Font << >> >>".into(),
        "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] >>".into(),
        "<< /CA 0.5 >>".into(),
        "null".into(),
    ]));
    let patterns = doc.page_pattern_resources(0).expect("reads patterns");
    assert_eq!(patterns.len(), 3);

    let tile = entry(&patterns, "Tile");
    assert_eq!(tile.object, Some(ObjectId::new(7, 0)));
    assert_eq!(tile.pattern_type, 1);
    assert_eq!(tile.paint_type, Some(1));
    assert_eq!(tile.tiling_type, Some(2));
    let bbox = tile.bbox.expect("bbox");
    assert_eq!(
        (bbox.x0, bbox.y0, bbox.x1, bbox.y1),
        (0.0, 0.0, 100.0, 50.0)
    );
    assert_eq!(tile.x_step, Some(12.0));
    assert_eq!(tile.y_step, Some(-5.0));
    assert_eq!(tile.matrix, Some([1.0, 0.0, 0.0, 1.0, 5.0, 7.0]));
    assert_eq!(
        tile.resources,
        Some(Dictionary::from(vec![(
            b"Font".to_vec(),
            Object::Dictionary(Dictionary::new())
        )]))
    );
    assert_eq!(tile.stream.as_deref(), Some(&b"0 0 m"[..]));
    assert_eq!(tile.shading, None);
    assert_eq!(tile.ext_gstate, None);

    let shade = entry(&patterns, "Shade");
    assert_eq!(shade.object, None);
    assert_eq!(shade.pattern_type, 2);
    assert_eq!(shade.matrix, Some([1.0, 0.0, 0.0, 1.0, 5.0, 7.0]));
    assert_eq!(shade.shading_object, Some(ObjectId::new(13, 0)));
    assert!(
        matches!(shade.shading, Some(Object::Dictionary(_))),
        "resolved shading dictionary"
    );
    assert_eq!(
        shade
            .ext_gstate
            .as_ref()
            .and_then(|state| state.get(b"CA"))
            .cloned(),
        Some(Object::Real(0.5))
    );
    assert_eq!(shade.stream, None);

    let plain = entry(&patterns, "Plain");
    assert_eq!(plain.paint_type, Some(2));
    assert_eq!(plain.tiling_type, Some(3));
    assert_eq!(plain.x_step, Some(15.5));
    assert_eq!(plain.matrix, Some([1.0, 0.0, 0.0, 1.0, 2.0, 3.0]));
    assert_eq!(plain.stream, None);

    assert!(doc.page_pattern_resources(1).expect("absent").is_empty());
    assert!(doc.page_pattern_resources(2).is_err());
}

#[test]
fn reads_inherited_resources_and_treats_null_as_absent() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /Resources << \
         /Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 1 /YStep 1 /Matrix null >> >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Pattern null >>".into(),
    ]));
    let patterns = doc.page_pattern_resources(0).expect("inherited");
    assert_eq!(patterns.len(), 1);
    assert_eq!(patterns[0].matrix, None);
    assert!(doc.page_pattern_resources(1).expect("null map").is_empty());
}

#[test]
fn refuses_malformed_patterns_and_bounds() {
    let bad = [
        "/Pattern 42",
        "/Pattern << /P 42 >>",
        "/Pattern << /P << /Type /NotPattern /PatternType 1 /PaintType 1 \
         /TilingType 1 /BBox [0 0 1 1] /XStep 1 /YStep 1 >> >>",
        "/Pattern << /P << /PatternType 3 >> >>",
        "/Pattern << /P << /PatternType 1.0 >> >>",
        "/Pattern << /P << /PaintType 1 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 3 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 1 /YStep 1 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 4 \
         /BBox [0 0 1 1] /XStep 1 /YStep 1 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1] /XStep 1 /YStep 1 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 true 1] /XStep 1 /YStep 1 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 0 /YStep 1 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 1 /YStep 0 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep (1) /YStep 1 >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 1 /YStep 1 /Matrix [1 0 0 1 0] >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 1 /YStep 1 /Matrix [1 0 0 1 0 0 0] >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 1 /YStep 1 /Matrix (bad) >> >>",
        "/Pattern << /P << /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 1 1] /XStep 1 /YStep 1 /Resources 2 >> >>",
        "/Pattern << /P << /PatternType 2 >> >>",
        "/Pattern << /P << /PatternType 2 /Shading 42 >> >>",
        "/Pattern << /P << /PatternType 2 /Shading null >> >>",
        "/Pattern << /P << /PatternType 2 /Shading << >> /ExtGState 1 >> >>",
        "/Pattern << /P << /PatternType 2 /Shading << >> /Matrix [1 0 0] >> >>",
        "/Pattern << / << /PatternType 2 /Shading << >> >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_pattern_resources(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/Pattern << {long_name} << /PatternType 2 /Shading << >> >> >>"
        )))
        .page_pattern_resources(0)
        .is_err()
    );
    let entries = (0..=4096)
        .map(|index| format!("/P{index} << /PatternType 2 /Shading << >> >>"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!("/Pattern << {entries} >>")))
            .page_pattern_resources(0)
            .expect_err("4097 map entries exceed the cap")
            .to_string()
            .contains("4096")
    );
    let pattern_entries = (0..=4096)
        .map(|index| format!("/K{index} {index}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!(
            "/Pattern << /P << /PatternType 2 /Shading << >> {pattern_entries} >> >>"
        )))
        .page_pattern_resources(0)
        .is_err()
    );
    let cyclic = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /Pattern 4 0 R >> >>"
            .into(),
        "<< /P 5 0 R >>".into(),
        "6 0 R".into(),
        "5 0 R".into(),
    ]);
    assert!(open(&cyclic).page_pattern_resources(0).is_err());
}
