//! Page `/Resources /Shading` function dictionary details (§7.10, §8.7.4).

use pdf2::{Document, Error, ShadingFunctionDetail};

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

/// A one-page document whose `/Shading /S0` is object 4, a shading dictionary
/// carrying the given function body as object 5.
fn shading_page(function: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /Shading << /S0 4 0 R >> >> >>"
            .into(),
        "<< /Function 5 0 R >>".into(),
        function.into(),
    ])
}

/// A one-page document whose `/Shading /S0` is an inline dictionary carrying
/// the given `/Function` value.
fn function_page(function: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources \
             << /Shading << /S0 << /Function {function} >> >> >> >>"
        ),
    ])
}

fn find<'a>(details: &'a [ShadingFunctionDetail], name: &str) -> &'a ShadingFunctionDetail {
    details
        .iter()
        .find(|detail| detail.name == name)
        .unwrap_or_else(|| panic!("named shading {name}"))
}

#[test]
fn reads_all_function_types_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << \
         /Shading << /Sampled << /Function 4 0 R >> /Exponential << /Function 5 0 R >> \
         /Stitching << /Function 6 0 R >> /Calculator << /Function 7 0 R >> \
         /NoFunction 8 0 R /NullFunction << /Function null >> /Null null >> >> >>"
            .into(),
        "<< /FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] /BitsPerSample 8 \
         /Order 1 /Encode [0 1] /Decode [0 1] /Interpolate true /Length 2 >>\n\
         stream\nAB\nendstream"
            .into(),
        "<< /FunctionType 2 /Domain [0 1] /Range [0 1] /C0 [0] /C1 [1] /N 2 >>".into(),
        "<< /FunctionType 3 /Domain [0 1] /Range [0 1] /Functions [9 0 R 10 0 R] \
         /Bounds [0.5] /Encode [0 1 0 1] >>"
            .into(),
        "<< /FunctionType 4 /Domain [0 1] /Range [0 1] /Length 11 >>\n\
         stream\n{ dup mul }\nendstream"
            .into(),
        "<< /ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 \
         /BitsPerComponent 8 /BitsPerFlag 2 /Decode [0 1 0 1] /Length 2 >>\n\
         stream\nAB\nendstream"
            .into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 3 >>".into(),
    ]));
    let details = doc
        .page_shading_function_details(0)
        .expect("reads functions");
    assert_eq!(details.len(), 4);

    let sampled = find(&details, "Sampled");
    assert_eq!(sampled.object, None);
    let function = &sampled.function;
    assert_eq!(function.object.map(|id| id.number), Some(4));
    assert_eq!(function.function_type, 0);
    assert_eq!(function.domain, vec![0.0, 1.0]);
    assert_eq!(function.range.as_deref(), Some(&[0.0, 1.0][..]));
    assert_eq!(function.size.as_deref(), Some(&[2][..]));
    assert_eq!(function.bits_per_sample, Some(8));
    assert_eq!(function.order, Some(1));
    assert_eq!(function.encode.as_deref(), Some(&[0.0, 1.0][..]));
    assert_eq!(function.decode.as_deref(), Some(&[0.0, 1.0][..]));
    assert_eq!(function.interpolate, Some(true));
    assert!(function.functions.is_empty());
    assert_eq!(function.bounds, None);
    assert_eq!(function.program, None);
    assert_eq!(function.c0, None);
    assert_eq!(function.n, None);

    let exponential = find(&details, "Exponential");
    let function = &exponential.function;
    assert_eq!(function.object.map(|id| id.number), Some(5));
    assert_eq!(function.function_type, 2);
    assert_eq!(function.c0.as_deref(), Some(&[0.0][..]));
    assert_eq!(function.c1.as_deref(), Some(&[1.0][..]));
    assert_eq!(function.n, Some(2.0));
    assert_eq!(function.size, None);

    let stitching = find(&details, "Stitching");
    let function = &stitching.function;
    assert_eq!(function.object.map(|id| id.number), Some(6));
    assert_eq!(function.function_type, 3);
    assert_eq!(function.bounds.as_deref(), Some(&[0.5][..]));
    assert_eq!(function.encode.as_deref(), Some(&[0.0, 1.0, 0.0, 1.0][..]));
    assert_eq!(function.functions.len(), 2);
    assert_eq!(function.functions[0].function_type, 2);
    assert_eq!(function.functions[0].object.map(|id| id.number), Some(9));
    assert_eq!(function.functions[1].object.map(|id| id.number), Some(10));
    assert_eq!(function.functions[1].n, Some(3.0));

    let calculator = find(&details, "Calculator");
    let function = &calculator.function;
    assert_eq!(function.object.map(|id| id.number), Some(7));
    assert_eq!(function.function_type, 4);
    assert_eq!(function.program.as_deref(), Some("{ dup mul }"));
    assert_eq!(function.domain, vec![0.0, 1.0]);
}

#[test]
fn absent_resources_shading_and_functions_yield_empty() {
    let no_resources = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]));
    assert!(
        no_resources
            .page_shading_function_details(0)
            .unwrap()
            .is_empty()
    );

    let no_shading = open(&one_page(""));
    assert!(
        no_shading
            .page_shading_function_details(0)
            .unwrap()
            .is_empty()
    );

    let null_shading = open(&one_page("/Shading null"));
    assert!(
        null_shading
            .page_shading_function_details(0)
            .unwrap()
            .is_empty()
    );

    let no_function = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << \
         /Shading << /S0 4 0 R >> >> >>"
            .into(),
        "<< /ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 \
         /BitsPerComponent 8 /BitsPerFlag 2 /Decode [0 1 0 1] /Length 2 >>\n\
         stream\nAB\nendstream"
            .into(),
    ]));
    assert!(
        no_function
            .page_shading_function_details(0)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn resolves_indirect_resources_shading_and_function() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 4 0 R >>".into(),
        "<< /Shading 5 0 R >>".into(),
        "<< /S0 6 0 R >>".into(),
        "<< /Function 7 0 R >>".into(),
        "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".into(),
    ]));
    let details = doc
        .page_shading_function_details(0)
        .expect("reads functions");
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].name, "S0");
    assert_eq!(details[0].object.map(|id| id.number), Some(6));
    assert_eq!(details[0].function.object.map(|id| id.number), Some(7));
    assert_eq!(details[0].function.function_type, 2);
}

#[test]
fn refuses_malformed_function_values() {
    let cases: &[(&str, &str)] = &[
        ("missing /FunctionType", "<< /Domain [0 1] >>"),
        (
            "missing /Domain",
            "<< /FunctionType 2 /C0 [0] /C1 [1] /N 1 >>",
        ),
        (
            "odd /Domain",
            "<< /FunctionType 2 /Domain [0] /C0 [0] /C1 [1] /N 1 >>",
        ),
        (
            "sampled without /Size",
            "<< /FunctionType 0 /Domain [0 1] /Length 2 >>\nstream\nAB\nendstream",
        ),
        (
            "sampled with zero /Size",
            "<< /FunctionType 0 /Domain [0 1] /Size [0] /Length 2 >>\nstream\nAB\nendstream",
        ),
        (
            "sampled with bad /BitsPerSample",
            "<< /FunctionType 0 /Domain [0 1] /Size [2] /BitsPerSample 3 /Length 2 >>\nstream\nAB\nendstream",
        ),
        (
            "sampled without a stream",
            "<< /FunctionType 0 /Domain [0 1] /Size [2] >>",
        ),
        (
            "exponential without /N",
            "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] >>",
        ),
        (
            "stitching without /Functions",
            "<< /FunctionType 3 /Domain [0 1] /Bounds [0.5] /Encode [0 1 0 1] >>",
        ),
        (
            "stitching with a non-array /Functions",
            "<< /FunctionType 3 /Domain [0 1] /Functions 42 >>",
        ),
        (
            "calculator without a stream",
            "<< /FunctionType 4 /Domain [0 1] >>",
        ),
        ("unknown type 5", "<< /FunctionType 5 /Domain [0 1] >>"),
        ("a non-dictionary function", "42"),
    ];
    for (what, body) in cases {
        let doc = open(&shading_page(body));
        let error = doc.page_shading_function_details(0).expect_err(what);
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{what} returned {error:?}"
        );
    }
}

#[test]
fn refuses_malformed_function_entries() {
    let cases: &[(&str, &str)] = &[
        ("a non-dictionary /Function", "42"),
        ("a string /Function", "(hello)"),
        ("an array /Function", "[0 1]"),
    ];
    for (what, value) in cases {
        let doc = open(&function_page(value));
        let error = doc.page_shading_function_details(0).expect_err(what);
        assert!(
            matches!(error, Error::Malformed { .. }),
            "{what} returned {error:?}"
        );
    }
}

#[test]
fn refuses_type_one_by_name() {
    let doc = open(&shading_page("<< /FunctionType 1 /Domain [0 1] >>"));
    assert!(matches!(
        doc.page_shading_function_details(0),
        Err(Error::Unsupported { .. })
    ));
}

#[test]
fn refuses_oversized_sample_tables() {
    let doc = open(&shading_page(
        "<< /FunctionType 0 /Domain [0 1] /Size [65536 257] /Length 2 >>\nstream\nAB\nendstream",
    ));
    assert!(matches!(
        doc.page_shading_function_details(0),
        Err(Error::TooMany { .. })
    ));
}

#[test]
fn bounds_cyclic_stitching() {
    let cyclic = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << \
         /Shading << /S0 4 0 R >> >> >>"
            .into(),
        "<< /Function 5 0 R >>".into(),
        "<< /FunctionType 3 /Domain [0 1] /Functions [5 0 R] /Bounds [0.5] /Encode [0 1 0 1] >>"
            .into(),
    ]));
    assert!(matches!(
        cyclic.page_shading_function_details(0),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn refuses_malformed_shading_resources() {
    let non_dictionary_shading = open(&one_page("/Shading 42"));
    assert!(matches!(
        non_dictionary_shading.page_shading_function_details(0),
        Err(Error::Malformed { .. })
    ));

    let non_dictionary_entry = open(&one_page("/Shading << /S0 42 >>"));
    assert!(matches!(
        non_dictionary_entry.page_shading_function_details(0),
        Err(Error::Malformed { .. })
    ));

    let out_of_range = open(&one_page("/Shading << >>"));
    assert!(matches!(
        out_of_range.page_shading_function_details(1),
        Err(Error::Malformed { .. })
    ));
}
