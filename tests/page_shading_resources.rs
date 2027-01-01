//! Page `/Resources /Shading` resource details (§8.7.4 Table 77).

use pdf2::{Dictionary, Document, Error, Object, ShadingFunction};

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

fn function_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("FunctionType", Object::Integer(2));
    dict.insert(
        "Domain",
        Object::array([Object::Integer(0), Object::Integer(1)]),
    );
    dict.insert("C0", Object::array([Object::Integer(0)]));
    dict.insert("C1", Object::array([Object::Integer(1)]));
    dict.insert("N", Object::Integer(1));
    dict
}

#[test]
fn reads_shading_types_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Shading << /T1 6 0 R /T2 7 0 R /Null null /T3 14 0 R \
         /T4 8 0 R /T5 9 0 R /T6 10 0 R /T7 11 0 R \
         /Missing << /ShadingType 2 /ColorSpace 15 0 R \
         /Coords [0 0 10 0] /Function 13 0 R >> >> /ColorSpace << >> >>"
            .into(),
        "<< /ShadingType 1 /ColorSpace /DeviceRGB /Background [0 0.5 1] \
         /BBox [0 0 10 10] /AntiAlias true /Domain [0 1 0 1] \
         /Matrix [1 0 0 1 0 0] /Function 12 0 R >>"
            .into(),
        "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 10 0] \
         /Domain [0 1] /Function 13 0 R /Extend [true false] >>"
            .into(),
        "<< /ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 \
         /BitsPerComponent 8 /BitsPerFlag 2 /Decode [0 1 0 1] \
         /Function 13 0 R /Length 2 >>\nstream\nAB\nendstream"
            .into(),
        "<< /ShadingType 5 /ColorSpace /DeviceRGB /VerticesPerRow 3 \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /Decode [0 1 0 1] /Length 1 >>\n\
         stream\nC\nendstream"
            .into(),
        "<< /ShadingType 6 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 \
         /BitsPerComponent 8 /BitsPerFlag 1 /Decode [0 1 0 1] >>"
            .into(),
        "<< /ShadingType 7 /ColorSpace /DeviceRGB /BitsPerCoordinate 4 \
         /BitsPerComponent 4 /BitsPerFlag 1 /Decode [0 1 0 1] >>"
            .into(),
        "<< /FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] /BitsPerSample 8 \
         /Length 2 >>\nstream\nAB\nendstream"
            .into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".into(),
        "<< /ShadingType 3 /ColorSpace /DeviceRGB /Coords [0 0 1 10 10 3] \
         /Domain [0 1] /Function 13 0 R /Extend [false true] >>"
            .into(),
        "/DeviceRGB".into(),
    ]));
    let details = doc.page_shading_resources(0).expect("reads shadings");
    assert_eq!(details.len(), 8);
    let find = |name: &str| {
        details
            .iter()
            .find(|detail| detail.name == name)
            .expect("named shading")
    };
    let t1 = find("T1");
    assert_eq!(t1.object.map(|id| id.number), Some(6));
    assert_eq!(t1.shading_type, 1);
    assert_eq!(t1.color_space, Object::Name(b"DeviceRGB".to_vec()));
    assert_eq!(t1.background, Some(vec![0.0, 0.5, 1.0]));
    assert_eq!(t1.bbox, Some([0.0, 0.0, 10.0, 10.0]));
    assert_eq!(t1.anti_alias, Some(true));
    assert_eq!(t1.domain, Some(vec![0.0, 1.0, 0.0, 1.0]));
    assert_eq!(t1.matrix, Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
    match &t1.function {
        Some(ShadingFunction::Stream(stream)) => assert_eq!(stream.data(), b"AB"),
        other => panic!("expected function stream, got {other:?}"),
    }
    let t2 = find("T2");
    assert_eq!(t2.shading_type, 2);
    assert_eq!(t2.coords, Some(vec![0.0, 0.0, 10.0, 0.0]));
    assert_eq!(t2.domain, Some(vec![0.0, 1.0]));
    assert_eq!(t2.extend, Some([true, false]));
    assert_eq!(
        t2.function,
        Some(ShadingFunction::Dictionary(function_dict()))
    );
    assert!(details.iter().all(|detail| detail.name != "Null"));
    let t3 = find("T3");
    assert_eq!(t3.shading_type, 3);
    assert_eq!(t3.coords, Some(vec![0.0, 0.0, 1.0, 10.0, 10.0, 3.0]));
    assert_eq!(t3.extend, Some([false, true]));
    let t4 = find("T4");
    assert_eq!(t4.object.map(|id| id.number), Some(8));
    assert_eq!(t4.shading_type, 4);
    assert_eq!(t4.bits_per_coordinate, Some(8));
    assert_eq!(t4.bits_per_component, Some(8));
    assert_eq!(t4.bits_per_flag, Some(2));
    assert_eq!(t4.decode, Some(vec![0.0, 1.0, 0.0, 1.0]));
    assert!(t4.function.is_some());
    let t5 = find("T5");
    assert_eq!(t5.shading_type, 5);
    assert_eq!(t5.vertices_per_row, Some(3));
    assert_eq!(t5.bits_per_flag, None);
    let t6 = find("T6");
    assert_eq!(t6.shading_type, 6);
    assert_eq!(t6.bits_per_flag, Some(1));
    let t7 = find("T7");
    assert_eq!(t7.shading_type, 7);
    assert_eq!(t7.bits_per_coordinate, Some(4));
    let missing = find("Missing");
    assert_eq!(missing.color_space, Object::Name(b"DeviceRGB".to_vec()));
    assert_eq!(missing.domain, None);
    assert_eq!(
        missing.function,
        Some(ShadingFunction::Dictionary(function_dict()))
    );
    assert!(
        doc.page_shading_resources(1)
            .expect("missing resources")
            .is_empty()
    );
}

#[test]
fn reads_inherited_resources_and_skips_null_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 \
         /Resources << /Shading << /Inh << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] \
         /C1 [1] /N 1 >> >> >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Shading null >>".into(),
    ]));
    let details = doc.page_shading_resources(0).expect("inherited");
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].name, "Inh");
    assert_eq!(details[0].coords, Some(vec![0.0, 0.0, 1.0, 0.0]));
    assert!(doc.page_shading_resources(1).expect("null map").is_empty());
}

#[test]
fn refuses_malformed_and_over_cap_shadings() {
    let bad = [
        "/Shading 42",
        "/Shading << /S 42 >>",
        "/Shading << /S << /ColorSpace /DeviceRGB >> >>",
        "/Shading << /S << /ShadingType 0 /ColorSpace /DeviceRGB >> >>",
        "/Shading << /S << /ShadingType 8 /ColorSpace /DeviceRGB >> >>",
        "/Shading << /S << /ShadingType (2) /ColorSpace /DeviceRGB >> >>",
        "/Shading << /S << /ShadingType 2 >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace 42 >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
         /Background [] >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
         /Background [0 /x] >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
         /BBox [0 0 1] >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
         /AntiAlias 1 >> >>",
        "/Shading << /S << /ShadingType 1 /ColorSpace /DeviceRGB /Domain [0 1] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Domain [0 1 0 1] /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 1 0] /Function 42 >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 1 0] /Function [<< /FunctionType 2 >>] >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 1 0] /Function << /FunctionType 9 >> >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain 5 >> >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 1 0] /Function << /FunctionType 2 /N 0 >> >> >>",
        "/Shading << /S << /ShadingType 1 /ColorSpace /DeviceRGB >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >>",
        "/Shading << /S << /ShadingType 3 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
         /Extend [true] >> >>",
        "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
         /Extend [true 1] >> >>",
        "/Shading << /S << /ShadingType 4 /ColorSpace /DeviceRGB \
         /BitsPerCoordinate 0 /BitsPerComponent 8 /BitsPerFlag 2 \
         /Decode [0 1] >> >>",
        "/Shading << /S << /ShadingType 4 /ColorSpace /DeviceRGB \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /Decode [0 1] >> >>",
        "/Shading << /S << /ShadingType 4 /ColorSpace /DeviceRGB \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /BitsPerFlag 2 >> >>",
        "/Shading << /S << /ShadingType 5 /ColorSpace /DeviceRGB \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /Decode [0 1] >> >>",
        "/Shading << /S << /ShadingType 5 /ColorSpace /DeviceRGB /VerticesPerRow 1 \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /Decode [0 1] >> >>",
        "/Shading << /S << /ShadingType 6 /ColorSpace /DeviceRGB \
         /BitsPerCoordinate 8 /BitsPerComponent 8 /BitsPerFlag 2 \
         /Decode [0 1 /x] >> >>",
        "/Shading << / /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_shading_resources(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/Shading << {long_name} << /ShadingType 2 /ColorSpace /DeviceRGB \
             /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] \
             /C1 [1] /N 1 >> >> >>"
        )))
        .page_shading_resources(0)
        .is_err()
    );
    let cyclic = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /Shading << /S 4 0 R >> >> >>"
            .into(),
        "4 0 R".into(),
    ]));
    assert!(cyclic.page_shading_resources(0).is_err());
    let entries = (0..=4096)
        .map(|index| format!("/S{index} << /ShadingType 1 /ColorSpace /DeviceRGB >>"))
        .collect::<Vec<_>>()
        .join(" ");
    let error = open(&one_page(&format!("/Shading << {entries} >>")))
        .page_shading_resources(0)
        .expect_err("4097 entries exceed the cap");
    assert!(matches!(error, Error::TooMany { .. }));
    let mut nested = String::from("<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>");
    for _ in 0..10 {
        nested = format!(
            "<< /FunctionType 3 /Domain [0 1] /Functions [{nested}] /Bounds [0] \
             /Encode [0 1] >>"
        );
    }
    assert!(
        open(&one_page(&format!(
            "/Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB \
             /Coords [0 0 1 0] /Function {nested} >> >>"
        )))
        .page_shading_resources(0)
        .is_err()
    );
}
