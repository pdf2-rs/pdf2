//! Page `/Resources /ColorSpace` resource entries (§8.6.5): reading and
//! authoring.

use pdf2::{
    Dictionary, Document, MutableDocument, Object, ObjectId, PageColorSpaceDetails,
    PageColorSpaceResource,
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

fn page_with_objects(resources: &str, extra: &[String]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << {resources} >> >>"
        ),
    ];
    objects.extend_from_slice(extra);
    pdf(&objects)
}

fn resource(name: &str, color_space: Object) -> PageColorSpaceResource {
    PageColorSpaceResource {
        name: name.to_string(),
        object_id: None,
        family: String::new(),
        color_space,
        details: PageColorSpaceDetails::Named,
    }
}

#[test]
fn reads_every_variant_and_preserves_details() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ColorSpace << \
         /Gray [/CalGray << /WhitePoint [0.95 1 1.09] /BlackPoint [0 0 0] /Gamma 2.2 >>] \
         /Rgb 6 0 R \
         /Lab [/Lab << /WhitePoint [0.95 1 1.09] /Range [-100 100 -100 100] >>] \
         /Icc [/ICCBased 7 0 R] \
         /Idx [/Indexed /DeviceRGB 255 8 0 R] \
         /Sep [/Separation /Spot /DeviceCMYK 9 0 R] \
         /DevN [/DeviceN [/Cyan /Magenta] /DeviceRGB 9 0 R \
         << /Subtype /NChannel /Colorants << /Cyan /Cyan >> \
         /Process << /Cyan /Cyan >> >>] \
         /Pat [/Pattern /DeviceRGB] \
         /Direct /DeviceRGB \
         /Other [/Foo 1] >> >>"
            .into(),
        "[/CalRGB << /WhitePoint [1 1 1] /Gamma [2.2 2.2 2.2] \
         /Matrix [1 0 0 0 1 0 0 0 1] >>]"
            .into(),
        "<< /N 3 /Alternate /DeviceRGB /Range [0 1 0 1 0 1] \
         /Metadata 11 0 R /Length 0 >>\nstream\n\nendstream"
            .into(),
        "<< /Length 3 >>\nstream\nabc\nendstream".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        "<< /Type /Metadata /Subtype /XML /Length 0 >>\nstream\n\nendstream".into(),
    ]));
    let resources = doc.page_color_space_resources(0).expect("reads resources");
    assert_eq!(resources.len(), 10);
    let find = |name: &str| {
        resources
            .iter()
            .find(|resource| resource.name == name)
            .expect("named resource")
    };

    let gray = find("Gray");
    assert_eq!(gray.family, "CalGray");
    assert_eq!(
        gray.details,
        PageColorSpaceDetails::CalGray(pdf2::CalGrayColorSpace {
            white_point: Some([0.95, 1.0, 1.09]),
            black_point: Some([0.0; 3]),
            gamma: Some(2.2),
        })
    );
    let rgb = find("Rgb");
    assert_eq!(rgb.object_id, Some(ObjectId::new(6, 0)));
    assert_eq!(
        rgb.details,
        PageColorSpaceDetails::CalRgb(pdf2::CalRgbColorSpace {
            white_point: Some([1.0; 3]),
            black_point: None,
            gamma: Some([2.2, 2.2, 2.2]),
            matrix: Some([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        })
    );
    assert_eq!(
        find("Lab").details,
        PageColorSpaceDetails::Lab(pdf2::LabColorSpace {
            white_point: Some([0.95, 1.0, 1.09]),
            black_point: None,
            range: Some([-100.0, 100.0, -100.0, 100.0]),
        })
    );
    assert_eq!(
        find("Icc").details,
        PageColorSpaceDetails::IccBased(pdf2::IccBasedColorSpace {
            components: 3,
            alternate: Some(Object::name("DeviceRGB")),
            range: Some(vec![0.0, 1.0, 0.0, 1.0, 0.0, 1.0]),
            metadata: Some(ObjectId::new(11, 0)),
        })
    );
    assert_eq!(
        find("Idx").details,
        PageColorSpaceDetails::Indexed(pdf2::IndexedColorSpace {
            base: Object::name("DeviceRGB"),
            hival: 255,
            lookup: Object::Reference(ObjectId::new(8, 0)),
        })
    );
    assert_eq!(
        find("Sep").details,
        PageColorSpaceDetails::Separation(pdf2::SeparationColorSpace {
            colorant: "Spot".into(),
            alternate: Object::name("DeviceCMYK"),
            tint_transform: Object::Reference(ObjectId::new(9, 0)),
        })
    );
    let dev_n = find("DevN");
    let PageColorSpaceDetails::DeviceN(dev_n) = &dev_n.details else {
        panic!("DeviceN");
    };
    assert_eq!(dev_n.names, ["Cyan", "Magenta"]);
    assert_eq!(dev_n.alternate, Object::name("DeviceRGB"));
    assert_eq!(dev_n.tint_transform, Object::Reference(ObjectId::new(9, 0)));
    let attributes = dev_n.attributes.as_ref().expect("attributes");
    assert_eq!(attributes.subtype.as_deref(), Some("NChannel"));
    assert_eq!(
        attributes
            .colorants
            .as_ref()
            .and_then(|dict| dict.get(b"Cyan")),
        Some(&Object::name("Cyan"))
    );
    assert!(attributes.process.is_some());
    assert_eq!(
        find("Pat").details,
        PageColorSpaceDetails::Pattern(pdf2::PatternColorSpace {
            base: Some(Object::name("DeviceRGB")),
        })
    );
    assert_eq!(find("Direct").details, PageColorSpaceDetails::Named);
    assert_eq!(find("Other").details, PageColorSpaceDetails::Other);
    assert_eq!(find("Other").family, "Foo");
    assert!(
        doc.page_color_space_resources(1)
            .expect("empty page")
            .is_empty()
    );
    assert!(doc.page_color_space_resources(2).is_err());
}

#[test]
fn refuses_malformed_entries_and_bounds() {
    let bad = [
        "/ColorSpace 42",
        "/ColorSpace << /CS 42 >>",
        "/ColorSpace << /CS [/CalGray 42] >>",
        "/ColorSpace << /CS [/CalGray << /WhitePoint [1 1] >>] >>",
        "/ColorSpace << /CS [/CalGray << /Gamma -1 >>] >>",
        "/ColorSpace << /CS [/CalRGB << /Matrix [1 2 3] >>] >>",
        "/ColorSpace << /CS [/Lab << /Range [0 1 2] >>] >>",
        "/ColorSpace << /CS [/ICCBased << /N 3 >>] >>",
        "/ColorSpace << /CS [/Indexed /DeviceRGB 256 (abc)] >>",
        "/ColorSpace << /CS [/Separation () /DeviceRGB << /FunctionType 2 >>] >>",
        "/ColorSpace << /CS [/Separation /Spot /DeviceRGB 42] >>",
        "/ColorSpace << /CS [/DeviceN [] /DeviceRGB << /FunctionType 2 >>] >>",
        "/ColorSpace << /CS [/DeviceN [/A] /DeviceRGB << /FunctionType 2 >> 42] >>",
        "/ColorSpace << /CS [/Pattern /DeviceRGB 1] >>",
        "/ColorSpace << /CS [/CalGray << /WhitePoint [1 1 1] >>] /CS2 [] >>",
        "/ColorSpace << /CS / >> ",
        "/ColorSpace << / << /N 1 >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_color_space_resources(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ColorSpace << {long_name} /DeviceRGB >>"
        )))
        .page_color_space_resources(0)
        .is_err()
    );
    let entries = (0..=4096)
        .map(|i| format!("/C{i} /DeviceRGB"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!("/ColorSpace << {entries} >>")))
            .page_color_space_resources(0)
            .expect_err("4097 entries exceed cap")
            .to_string()
            .contains("4096")
    );
    let names = (0..=32)
        .map(|i| format!("/N{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!(
            "/ColorSpace << /CS [/DeviceN [{names}] /DeviceRGB << /FunctionType 2 >>] >>"
        )))
        .page_color_space_resources(0)
        .is_err()
    );

    for stream in [
        "<< /N 2 /Length 0 >>\nstream\n\nendstream",
        "<< /N 3 /Range [0 1] /Length 0 >>\nstream\n\nendstream",
        "<< /N 3 /Metadata 42 /Length 0 >>\nstream\n\nendstream",
        "<< /Length 0 >>\nstream\n\nendstream",
    ] {
        let doc = open(&page_with_objects(
            "/ColorSpace << /CS [/ICCBased 4 0 R] >>",
            &[stream.into()],
        ));
        assert!(doc.page_color_space_resources(0).is_err(), "{stream}");
    }
    let cyclic = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 4 0 R >>".into(),
        "<< /ColorSpace 5 0 R >>".into(),
        "5 0 R".into(),
    ]));
    assert!(cyclic.page_color_space_resources(0).is_err());
}

#[test]
fn set_update_clear_preserves_other_resources_and_is_shared_safe() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources 5 0 R /CustomKey (keep0) >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources 5 0 R /CustomKey (keep1) >>"
            .into(),
        "<< /ColorSpace << /CS1 [/ICCBased 6 0 R] /Old /DeviceGray >> \
         /Font << /F1 7 0 R >> >>"
            .into(),
        "<< /N 3 /Length 0 >>\nstream\n\nendstream".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>".into(),
    ]));
    let separation = Object::Array(vec![
        Object::name("Separation"),
        Object::name("Spot"),
        Object::name("DeviceCMYK"),
        Object::Reference(ObjectId::new(8, 0)),
    ]);
    let mut edit = MutableDocument::new(doc);
    edit.set_page_color_space_resource(0, &resource("New", separation.clone()))
        .expect("sets new entry");
    let saved = open(&edit.save_incremental().expect("saves"));
    let page0 = saved.page_color_space_resources(0).expect("reads page 0");
    assert_eq!(page0.len(), 3);
    let new = page0
        .iter()
        .find(|resource| resource.name == "New")
        .expect("New");
    assert_eq!(
        new.details,
        PageColorSpaceDetails::Separation(pdf2::SeparationColorSpace {
            colorant: "Spot".into(),
            alternate: Object::name("DeviceCMYK"),
            tint_transform: Object::Reference(ObjectId::new(8, 0)),
        })
    );
    assert_eq!(new.color_space, separation);
    // Other map entries, resources and page keys are preserved.
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"Font").is_some());
    let map = match resources.get(b"ColorSpace").expect("map") {
        Object::Dictionary(map) => map.clone(),
        other => panic!("map: {other:?}"),
    };
    assert!(map.contains_key(b"CS1"));
    assert!(map.contains_key(b"Old"));
    let page = saved.page(0).expect("page");
    assert!(
        saved
            .get_object(page.id.expect("indirect page"))
            .expect("page object")
            .as_dict()
            .expect("dict")
            .contains_key(b"CustomKey")
    );
    // The second page still shares the untouched original resources, and the
    // shared resource object itself was not modified.
    assert!(
        saved
            .page_color_space_resources(1)
            .expect("page 1")
            .iter()
            .all(|resource| resource.name != "New")
    );
    let shared = saved
        .get_object(ObjectId::new(5, 0))
        .expect("shared resources")
        .as_dict()
        .expect("dict")
        .clone();
    let shared_map = shared.get(b"ColorSpace").cloned().expect("shared map");
    let Object::Dictionary(shared_map) = shared_map else {
        panic!("shared map");
    };
    assert!(!shared_map.contains_key(b"New"));

    // Updating an existing entry replaces it and preserves the rest.
    let mut edit = MutableDocument::new(saved);
    edit.set_page_color_space_resource(0, &resource("Old", Object::name("DeviceRGB")))
        .expect("updates");
    let saved = open(&edit.save_incremental().expect("saves"));
    let page0 = saved.page_color_space_resources(0).expect("reads");
    assert_eq!(
        page0
            .iter()
            .find(|resource| resource.name == "Old")
            .expect("Old")
            .color_space,
        Object::name("DeviceRGB")
    );
    assert_eq!(page0.len(), 3);

    // Clearing one entry preserves the others, and clearing all removes the map.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_color_space_resource(0, "New")
        .expect("clears New");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(saved.page_color_space_resources(0).expect("reads").len(), 2);
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_color_space_resource(0, "Old")
        .expect("clears Old");
    edit.clear_page_color_space_resource(0, "CS1")
        .expect("clears CS1");
    let saved = open(&edit.save_incremental().expect("saves"));
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(!resources.contains_key(b"ColorSpace"));
    assert!(resources.get(b"Font").is_some());
    // Clearing again is a no-op.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_color_space_resource(0, "Missing")
        .expect("absent clear succeeds");
    assert!(edit.changes().is_empty());
}

#[test]
fn creates_missing_resources_and_validates_atomically() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_color_space_resource(0, &resource("CS", Object::name("DeviceRGB")))
        .expect("creates resources");
    let bytes = edit.save_incremental().expect("saves");
    let saved = open(&bytes);
    assert_eq!(
        saved.page_color_space_resources(0).expect("reads")[0].color_space,
        Object::name("DeviceRGB")
    );
    // Setting the same value is a no-op.
    let mut edit = MutableDocument::new(open(&bytes));
    edit.set_page_color_space_resource(0, &resource("CS", Object::name("DeviceRGB")))
        .expect("idempotent set");
    assert!(edit.changes().is_empty());
    let mut edit = MutableDocument::new(open(&bytes));
    edit.clear_page_color_space_resource(0, "CS")
        .expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(!resources.contains_key(b"ColorSpace"));

    // Invalid colour-space values, names and existing maps are refused
    // without changing the document.
    let long_name = "x".repeat(4097);
    let invalid = [
        Object::Integer(1),
        Object::Null,
        Object::Dictionary(Dictionary::new()),
        Object::name(""),
        Object::Array(Vec::new()),
        Object::Array(vec![Object::name("CalGray"), Object::Integer(1)]),
        Object::Array(vec![
            Object::name("Indexed"),
            Object::name("DeviceRGB"),
            Object::Integer(256),
            Object::string("abc"),
        ]),
    ];
    for value in invalid {
        let mut edit = MutableDocument::new(open(&one_page("/ColorSpace << /CS1 /DeviceRGB >>")));
        assert!(
            edit.set_page_color_space_resource(0, &resource("New", value.clone()))
                .is_err(),
            "{value:?}"
        );
        assert!(edit.changes().is_empty(), "{value:?}");
    }
    for name in [String::new(), long_name] {
        let mut edit = MutableDocument::new(open(&one_page("/ColorSpace << /CS1 /DeviceRGB >>")));
        assert!(
            edit.set_page_color_space_resource(0, &resource(&name, Object::name("DeviceRGB")))
                .is_err(),
            "{name:?}"
        );
        assert!(
            edit.clear_page_color_space_resource(0, &name).is_err(),
            "{name:?}"
        );
        assert!(edit.changes().is_empty());
    }
    for malformed in [
        "/ColorSpace 42",
        "/ColorSpace << /CS [] >>",
        "/ColorSpace << /CS 42 >>",
    ] {
        let mut edit = MutableDocument::new(open(&one_page(malformed)));
        assert!(
            edit.set_page_color_space_resource(0, &resource("New", Object::name("DeviceRGB")))
                .is_err(),
            "set: {malformed}"
        );
        assert!(
            edit.clear_page_color_space_resource(0, "CS").is_err(),
            "clear: {malformed}"
        );
        assert!(edit.changes().is_empty(), "{malformed}");
    }
    let entries = (0..4096)
        .map(|i| format!("/C{i} /DeviceRGB"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut full = MutableDocument::new(open(&one_page(&format!("/ColorSpace << {entries} >>"))));
    assert!(
        full.set_page_color_space_resource(0, &resource("New", Object::name("DeviceRGB")))
            .expect_err("4097 entries exceed cap")
            .to_string()
            .contains("4096")
    );
    assert!(full.changes().is_empty());
}
