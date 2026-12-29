//! Page prepress entries `/BoxColorInfo` and `/SeparationInfo`
//! (§14.11.2.2 Table 396, §14.11.4 Table 400).

use pdf2::{
    BoxColorInfo, BoxStyle, Document, DocumentBuilder, MutableDocument, Object, Rect,
    SeparationInfo,
};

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

fn two_page_pdf(extra: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /CustomKey (keep) /Rotate 90 {extra} >>"
        ),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 0 0] /N 1 >>".into(),
    ])
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn function_dictionary() -> pdf2::Dictionary {
    let mut dict = pdf2::Dictionary::new();
    dict.insert("FunctionType", Object::Integer(2));
    dict.insert(
        "Domain",
        Object::Array(vec![Object::Integer(0), Object::Integer(1)]),
    );
    dict.insert(
        "C0",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
        ]),
    );
    dict.insert(
        "C1",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(1),
            Object::Integer(0),
            Object::Integer(0),
        ]),
    );
    dict.insert("N", Object::Integer(1));
    dict
}

fn separation_color_space() -> Vec<Object> {
    vec![
        Object::name("Separation"),
        Object::name("Cyan"),
        Object::name("DeviceCMYK"),
        Object::Dictionary(function_dictionary()),
    ]
}

fn box_style(red: f64) -> BoxStyle {
    BoxStyle {
        color: [red, 0.25, 0.5],
        width: 2.0,
        style: "D".into(),
        dash: vec![4.0, 2.0],
    }
}

fn box_color_info() -> BoxColorInfo {
    BoxColorInfo {
        media_box: Some(BoxStyle {
            color: [0.1, 0.2, 0.3],
            width: 0.5,
            style: "S".into(),
            dash: vec![3.0],
        }),
        crop_box: Some(box_style(1.0)),
        bleed_box: Some(BoxStyle::default()),
        trim_box: Some(box_style(0.0)),
        art_box: Some(BoxStyle {
            color: [0.0, 0.5, 1.0],
            width: 1.5,
            style: "D".into(),
            dash: vec![1.0],
        }),
    }
}

fn separation_info() -> SeparationInfo {
    SeparationInfo {
        pages: vec![0, 1],
        device_colorant: "PANTONE 35 CV".into(),
        color_space: Some(separation_color_space()),
    }
}

#[test]
fn page_prepress_authoring_round_trips_updates_and_clears() {
    let doc = open(&two_page_pdf(""));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_box_color_info(0, &box_color_info())
        .expect("sets box colours");
    edit.set_page_separation_info(0, &separation_info())
        .expect("sets separation");
    let saved = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(
        saved.page_box_color_info(0).expect("reads"),
        Some(box_color_info())
    );
    assert_eq!(
        saved.page_separation_info(0).expect("reads"),
        Some(separation_info())
    );
    let page = saved.page(0).expect("page");
    let id = page.id.expect("indirect page");
    let dict = saved.get_object(id).expect("page object");
    assert_eq!(
        dict.as_dict()
            .and_then(|dict| dict.get(b"CustomKey"))
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".into())
    );
    assert_eq!(page.rotate, 90);

    let mut edit = MutableDocument::new(saved);
    let mut updated = box_color_info();
    updated.crop_box = None;
    updated.trim_box = Some(BoxStyle {
        color: [0.2, 0.4, 0.6],
        width: 4.0,
        style: "S".into(),
        dash: vec![8.0],
    });
    edit.set_page_box_color_info(0, &updated)
        .expect("updates box colours");
    let mut updated_sep = separation_info();
    updated_sep.pages = vec![1];
    updated_sep.device_colorant = "Magenta".into();
    updated_sep.color_space = None;
    edit.set_page_separation_info(1, &updated_sep)
        .expect("sets separation on page 2");
    let saved = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(saved.page_box_color_info(0).expect("reads"), Some(updated));
    assert_eq!(
        saved.page_separation_info(1).expect("reads"),
        Some(updated_sep)
    );
    assert_eq!(
        saved.page_separation_info(0).expect("reads"),
        Some(separation_info())
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_box_color_info(0)
        .expect("clears box colours");
    edit.clear_page_separation_info(0)
        .expect("clears separation");
    let cleared = Document::open(edit.save_incremental().expect("saves")).expect("opens");
    assert_eq!(cleared.page_box_color_info(0).expect("reads"), None);
    assert_eq!(cleared.page_separation_info(0).expect("reads"), None);
    let id = cleared.page(0).expect("page").id.expect("indirect page");
    let dict = cleared.get_object(id).expect("page object");
    assert_eq!(
        dict.as_dict()
            .and_then(|dict| dict.get(b"CustomKey"))
            .and_then(Object::as_string)
            .map(pdf2::PdfString::text_value),
        Some("keep".into())
    );
}

#[test]
fn page_prepress_authoring_refusals_are_atomic() {
    let doc = open(&two_page_pdf(""));
    let mut edit = MutableDocument::new(doc);
    let bad_boxes = [
        BoxColorInfo {
            crop_box: Some(BoxStyle {
                color: [f64::NAN, 0.0, 0.0],
                ..BoxStyle::default()
            }),
            ..BoxColorInfo::default()
        },
        BoxColorInfo {
            crop_box: Some(BoxStyle {
                color: [0.0, 1.1, 0.0],
                ..BoxStyle::default()
            }),
            ..BoxColorInfo::default()
        },
        BoxColorInfo {
            crop_box: Some(BoxStyle {
                width: f64::INFINITY,
                ..BoxStyle::default()
            }),
            ..BoxColorInfo::default()
        },
        BoxColorInfo {
            crop_box: Some(BoxStyle {
                width: -1.0,
                ..BoxStyle::default()
            }),
            ..BoxColorInfo::default()
        },
        BoxColorInfo {
            crop_box: Some(BoxStyle {
                style: String::new(),
                ..BoxStyle::default()
            }),
            ..BoxColorInfo::default()
        },
        BoxColorInfo {
            crop_box: Some(BoxStyle {
                dash: vec![1.0, f64::NAN],
                ..BoxStyle::default()
            }),
            ..BoxColorInfo::default()
        },
        BoxColorInfo {
            crop_box: Some(BoxStyle {
                dash: vec![-1.0],
                ..BoxStyle::default()
            }),
            ..BoxColorInfo::default()
        },
    ];
    for info in &bad_boxes {
        assert!(edit.set_page_box_color_info(0, info).is_err());
    }
    let bad_separations = [
        SeparationInfo {
            pages: Vec::new(),
            device_colorant: "Cyan".into(),
            color_space: None,
        },
        SeparationInfo {
            pages: vec![2],
            device_colorant: "Cyan".into(),
            color_space: None,
        },
        SeparationInfo {
            pages: vec![0],
            device_colorant: String::new(),
            color_space: None,
        },
        SeparationInfo {
            pages: vec![0],
            device_colorant: "x".repeat(4097),
            color_space: None,
        },
        SeparationInfo {
            pages: vec![0],
            device_colorant: "Cyan".into(),
            color_space: Some(vec![
                Object::name("Separation"),
                Object::name("Cyan"),
                Object::name("DeviceCMYK"),
            ]),
        },
        SeparationInfo {
            pages: vec![0],
            device_colorant: "Cyan".into(),
            color_space: Some(vec![
                Object::name("CalRGB"),
                Object::name("Cyan"),
                Object::name("DeviceCMYK"),
                Object::Dictionary(function_dictionary()),
            ]),
        },
        SeparationInfo {
            pages: vec![0],
            device_colorant: "Cyan".into(),
            color_space: Some(vec![
                Object::name("Separation"),
                Object::name("Cyan"),
                Object::Integer(1),
                Object::Dictionary(function_dictionary()),
            ]),
        },
        SeparationInfo {
            pages: vec![0],
            device_colorant: "Cyan".into(),
            color_space: Some(vec![
                Object::name("Separation"),
                Object::name("Cyan"),
                Object::name("DeviceCMYK"),
                Object::Integer(1),
            ]),
        },
        SeparationInfo {
            pages: vec![0],
            device_colorant: "Cyan".into(),
            color_space: Some(vec![
                Object::name("DeviceN"),
                Object::Array(vec![Object::name("A"); 33]),
                Object::name("DeviceCMYK"),
                Object::Dictionary(function_dictionary()),
            ]),
        },
    ];
    for info in &bad_separations {
        assert!(edit.set_page_separation_info(0, info).is_err());
    }
    assert!(edit.set_page_box_color_info(2, &box_color_info()).is_err());
    assert!(
        edit.set_page_separation_info(2, &separation_info())
            .is_err()
    );
    assert!(edit.clear_page_box_color_info(2).is_err());
    assert!(edit.clear_page_separation_info(2).is_err());
    assert!(
        edit.changes().is_empty(),
        "refusals must leave the overlay unchanged"
    );
    assert_eq!(edit.base().page_box_color_info(0).expect("reads"), None);
    assert_eq!(edit.base().page_separation_info(0).expect("reads"), None);

    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    let before = builder.save().expect("saves");
    assert!(builder.set_page_box_color_info(0, &bad_boxes[0]).is_err());
    assert!(
        builder
            .set_page_separation_info(0, &bad_separations[0])
            .is_err()
    );
    assert_eq!(builder.save().expect("saves"), before);
    assert!(
        builder
            .set_page_box_color_info(0, &box_color_info())
            .is_ok()
    );
    assert!(
        builder
            .set_page_separation_info(0, &separation_info())
            .is_ok()
    );
    let built = open(&builder.save().expect("saves"));
    assert_eq!(
        built.page_box_color_info(0).expect("reads"),
        Some(box_color_info())
    );
    assert_eq!(
        built.page_separation_info(0).expect("reads"),
        Some(separation_info())
    );
    assert!(builder.clear_page_box_color_info(0).is_ok());
    assert!(builder.clear_page_separation_info(0).is_ok());
    let cleared = open(&builder.save().expect("saves"));
    assert_eq!(cleared.page_box_color_info(0).expect("reads"), None);
    assert_eq!(cleared.page_separation_info(0).expect("reads"), None);
}
