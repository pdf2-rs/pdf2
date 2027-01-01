//! Page `/Resources /Shading` shading resource authoring (§8.7.4 Table 77).

use pdf2::{
    Dictionary, Document, Error, MutableDocument, Object, ShadingFunction, ShadingResourceEntries,
    Stream,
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

fn shading_bytes(doc: &Document, page_index: usize, name: &str) -> Option<Object> {
    let resources = doc.page(page_index).expect("page").resources?;
    let map = match resources.get(b"Shading")? {
        Object::Dictionary(map) => map.clone(),
        Object::Reference(id) => doc.get_object(*id).expect("map").as_dict().cloned()?,
        _ => return None,
    };
    match map.get(name.as_bytes())? {
        Object::Reference(id) => Some(doc.get_object(*id).expect("shading")),
        other => Some(other.clone()),
    }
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

fn function_stream() -> Stream {
    let mut dict = function_dict();
    dict.insert("Length", Object::Integer(3));
    Stream::new(dict, b"abc".to_vec())
}

fn base_entries(shading_type: u8) -> ShadingResourceEntries {
    ShadingResourceEntries {
        shading_type: Some(shading_type),
        color_space: Some(Object::Name(b"DeviceRGB".to_vec())),
        ..ShadingResourceEntries::default()
    }
}

fn type1_entries() -> ShadingResourceEntries {
    ShadingResourceEntries {
        color_space: Some(Object::array([Object::Name(b"DeviceRGB".to_vec())])),
        background: Some(vec![0.0, 0.25, 0.5]),
        bbox: Some([0.0, 0.0, 10.0, 10.0]),
        anti_alias: Some(true),
        domain: Some(vec![0.0, 1.0, 0.0, 1.0]),
        matrix: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        function: Some(ShadingFunction::Stream(function_stream())),
        ..base_entries(1)
    }
}

fn type2_entries(coords: [f64; 4], function: ShadingFunction) -> ShadingResourceEntries {
    ShadingResourceEntries {
        coords: Some(coords.to_vec()),
        domain: Some(vec![0.0, 1.0]),
        function: Some(function),
        extend: Some([true, false]),
        ..base_entries(2)
    }
}

fn mesh_entries(shading_type: u8) -> ShadingResourceEntries {
    ShadingResourceEntries {
        bits_per_coordinate: Some(8),
        bits_per_component: Some(8),
        bits_per_flag: (shading_type != 5).then_some(2),
        decode: Some(vec![0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0]),
        vertices_per_row: (shading_type == 5).then_some(3),
        function: None,
        ..base_entries(shading_type)
    }
}

#[test]
fn set_update_clear_preserves_other_entries_and_shared_resources() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Shading << /Existing << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 10 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] \
         /C1 [1] /N 1 >> /Extend [true false] /Custom 7 >> /Mesh 6 0 R >> \
         /ColorSpace << /Keep /DeviceRGB >> >>"
            .into(),
        "<< /ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 \
         /BitsPerComponent 8 /BitsPerFlag 2 /Decode [0 1 0 1] /Length 4 >>\n\
         stream\nABCD\nendstream"
            .into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_shading_resource(0, "New", &type1_entries())
        .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let shading = shading_bytes(&saved, 0, "New").expect("new shading");
    let Object::Dictionary(dict) = shading else {
        panic!("expected shading dictionary");
    };
    assert_eq!(dict.get(b"ShadingType"), Some(&Object::Integer(1)));
    assert_eq!(
        dict.get(b"ColorSpace"),
        Some(&Object::array([Object::Name(b"DeviceRGB".to_vec())]))
    );
    assert_eq!(
        dict.get(b"Background"),
        Some(&Object::array([
            Object::Real(0.0),
            Object::Real(0.25),
            Object::Real(0.5)
        ]))
    );
    assert_eq!(dict.get(b"AntiAlias"), Some(&Object::Boolean(true)));
    assert_eq!(
        dict.get(b"Matrix"),
        Some(&Object::array([
            Object::Real(1.0),
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(1.0),
            Object::Real(0.0),
            Object::Real(0.0)
        ]))
    );
    assert_eq!(
        dict.get(b"Domain"),
        Some(&Object::array([
            Object::Real(0.0),
            Object::Real(1.0),
            Object::Real(0.0),
            Object::Real(1.0)
        ]))
    );
    let function_id = match dict.get(b"Function") {
        Some(Object::Reference(id)) => *id,
        other => panic!("expected indirect function stream, got {other:?}"),
    };
    let function = saved.get_object(function_id).expect("function object");
    assert_eq!(function.as_stream().expect("stream").data(), b"abc");
    assert!(shading_bytes(&saved, 0, "Existing").is_some());
    assert!(shading_bytes(&saved, 0, "Mesh").is_some());
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert_eq!(
        resources.get(b"ColorSpace"),
        Some(&Object::Dictionary({
            let mut map = Dictionary::new();
            map.insert("Keep", Object::Name(b"DeviceRGB".to_vec()));
            map
        }))
    );
    // The second page still shares the untouched original resources.
    assert!(shading_bytes(&saved, 1, "New").is_none());
    let second = saved.page_shading_resources(1).expect("reads shared");
    assert_eq!(second.len(), 2);
    let mut edit = MutableDocument::new(saved);
    let update = ShadingResourceEntries {
        anti_alias: Some(false),
        coords: Some(vec![0.0, 0.0, 20.0, 0.0]),
        function: Some(ShadingFunction::Dictionary(function_dict())),
        ..base_entries(2)
    };
    edit.set_page_shading_resource(0, "Existing", &update)
        .expect("updates");
    edit.set_page_shading_resource(0, "Mesh", &{
        let mut entries = mesh_entries(4);
        entries.anti_alias = Some(true);
        entries
    })
    .expect("updates mesh stream");
    let saved = open(&edit.save_incremental().expect("saves"));
    let existing = shading_bytes(&saved, 0, "Existing").expect("existing");
    let Object::Dictionary(dict) = existing else {
        panic!("expected dictionary");
    };
    assert_eq!(dict.get(b"Custom"), Some(&Object::Integer(7)));
    assert_eq!(dict.get(b"Extend"), None);
    assert_eq!(dict.get(b"AntiAlias"), Some(&Object::Boolean(false)));
    assert!(matches!(dict.get(b"Function"), Some(Object::Dictionary(_))));
    let mesh = shading_bytes(&saved, 0, "Mesh").expect("mesh");
    let Object::Stream(stream) = mesh else {
        panic!("expected mesh stream");
    };
    assert_eq!(stream.data(), b"ABCD");
    assert_eq!(
        stream.dict().get(b"AntiAlias"),
        Some(&Object::Boolean(true))
    );
    assert_eq!(stream.dict().get(b"BitsPerFlag"), Some(&Object::Integer(2)));
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_shading_resource(0, "New").expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(shading_bytes(&saved, 0, "New").is_none());
    assert!(shading_bytes(&saved, 0, "Existing").is_some());
    assert!(shading_bytes(&saved, 0, "Mesh").is_some());
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_shading_resource(0, "New")
        .expect("idempotent");
    edit.clear_page_shading_resource(0, "Existing")
        .expect("clears existing");
    edit.clear_page_shading_resource(0, "Mesh")
        .expect("clears mesh");
    let saved = open(&edit.save_incremental().expect("saves"));
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"Shading").is_none());
    assert_eq!(
        resources.get(b"ColorSpace"),
        Some(&Object::Dictionary({
            let mut map = Dictionary::new();
            map.insert("Keep", Object::Name(b"DeviceRGB".to_vec()));
            map
        }))
    );
    assert_eq!(saved.page_shading_resources(0).expect("reads").len(), 0);
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page(
        "/Shading << /GS << /ShadingType 2 /ColorSpace /DeviceRGB \
         /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] \
         /C1 [1] /N 1 >> >> >> /ColorSpace << /Keep /DeviceRGB >>",
    ));
    let before = doc.page_shading_resources(0).expect("reads");
    let mut edit = MutableDocument::new(doc);
    let valid = type2_entries(
        [0.0, 0.0, 5.0, 0.0],
        ShadingFunction::Dictionary(function_dict()),
    );
    let mut bad_function = function_dict();
    bad_function.insert("FunctionType", Object::Integer(9));
    let mut nan_function = function_dict();
    nan_function.insert(
        "Domain",
        Object::array([Object::Real(f64::NAN), Object::Integer(1)]),
    );
    let too_many = {
        let mut dict = Dictionary::new();
        for index in 0..4097 {
            dict.insert(format!("K{index}"), Object::Integer(0));
        }
        dict
    };
    let invalid = [
        ShadingResourceEntries::default(),
        base_entries(0),
        base_entries(8),
        ShadingResourceEntries {
            shading_type: Some(1),
            ..Default::default()
        },
        ShadingResourceEntries {
            color_space: Some(Object::Integer(1)),
            ..base_entries(1)
        },
        ShadingResourceEntries {
            background: Some(vec![]),
            ..type1_entries()
        },
        ShadingResourceEntries {
            background: Some(vec![0.0; 33]),
            ..type1_entries()
        },
        ShadingResourceEntries {
            background: Some(vec![f64::NAN]),
            ..type1_entries()
        },
        ShadingResourceEntries {
            bbox: Some([0.0, f64::INFINITY, 1.0, 1.0]),
            ..type1_entries()
        },
        ShadingResourceEntries {
            domain: Some(vec![0.0, 1.0]),
            ..type1_entries()
        },
        ShadingResourceEntries {
            domain: Some(vec![0.0, f64::NAN, 0.0, 1.0]),
            ..type1_entries()
        },
        ShadingResourceEntries {
            matrix: Some([0.0, f64::NAN, 0.0, 0.0, 0.0, 0.0]),
            ..type1_entries()
        },
        ShadingResourceEntries {
            function: None,
            ..type1_entries()
        },
        ShadingResourceEntries {
            function: Some(ShadingFunction::Dictionary(bad_function)),
            ..type1_entries()
        },
        ShadingResourceEntries {
            function: Some(ShadingFunction::Dictionary(nan_function)),
            ..type1_entries()
        },
        ShadingResourceEntries {
            function: Some(ShadingFunction::Dictionary(too_many)),
            ..type1_entries()
        },
        ShadingResourceEntries {
            coords: None,
            ..type2_entries([0.0; 4], ShadingFunction::Dictionary(function_dict()))
        },
        ShadingResourceEntries {
            coords: Some(vec![0.0; 6]),
            ..type2_entries([0.0; 4], ShadingFunction::Dictionary(function_dict()))
        },
        ShadingResourceEntries {
            coords: Some(vec![0.0, 0.0, 1.0, f64::NAN]),
            ..type2_entries([0.0; 4], ShadingFunction::Dictionary(function_dict()))
        },
        ShadingResourceEntries {
            bits_per_coordinate: Some(0),
            ..mesh_entries(4)
        },
        ShadingResourceEntries {
            bits_per_component: Some(33),
            ..mesh_entries(4)
        },
        ShadingResourceEntries {
            bits_per_flag: Some(0),
            ..mesh_entries(4)
        },
        ShadingResourceEntries {
            decode: None,
            ..mesh_entries(4)
        },
        ShadingResourceEntries {
            bits_per_flag: None,
            ..mesh_entries(4)
        },
        ShadingResourceEntries {
            vertices_per_row: Some(1),
            ..mesh_entries(5)
        },
        ShadingResourceEntries {
            vertices_per_row: Some(32_770),
            ..mesh_entries(5)
        },
        ShadingResourceEntries {
            vertices_per_row: None,
            ..mesh_entries(5)
        },
    ];
    for value in &invalid {
        assert!(
            edit.set_page_shading_resource(0, "New", value).is_err(),
            "{value:?}"
        );
    }
    assert!(edit.set_page_shading_resource(1, "New", &valid).is_err());
    assert!(edit.set_page_shading_resource(0, "", &valid).is_err());
    let long_name = "x".repeat(4097);
    assert!(
        edit.set_page_shading_resource(0, &long_name, &valid)
            .is_err()
    );
    assert!(edit.clear_page_shading_resource(1, "GS").is_err());
    assert!(edit.clear_page_shading_resource(0, "").is_err());
    assert!(edit.changes().is_empty());
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(before, saved.page_shading_resources(0).expect("reads"));
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert_eq!(
        resources.get(b"ColorSpace"),
        Some(&Object::Dictionary({
            let mut map = Dictionary::new();
            map.insert("Keep", Object::Name(b"DeviceRGB".to_vec()));
            map
        }))
    );

    // A full shading map refuses a new name but updates existing names.
    let shadings = (0..4096)
        .map(|index| {
            format!(
                "/S{index} << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
                 /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >>"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut full = MutableDocument::new(open(&one_page(&format!("/Shading << {shadings} >>"))));
    let error = full
        .set_page_shading_resource(0, "New", &type1_entries())
        .expect_err("4097 entries exceed cap");
    assert!(matches!(error, Error::TooMany { .. }));
    full.set_page_shading_resource(0, "S0", &valid)
        .expect("existing name accepted");
    let saved = open(&full.save_incremental().expect("saves"));
    let updated = shading_bytes(&saved, 0, "S0").expect("state");
    let Object::Dictionary(dict) = updated else {
        panic!("expected dictionary");
    };
    assert!(dict.get(b"Coords").is_some());
}

#[test]
fn authoring_refuses_malformed_existing_shadings() {
    let malformed = [
        "/Shading << /GS << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >>",
        "/Shading << /GS << /ShadingType 9 /ColorSpace /DeviceRGB >> >>",
        "/Shading << /GS 42 >>",
        "/Shading 42",
        "/Shading << /GS << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] \
         /Function << /FunctionType 9 >> >> >>",
    ];
    let setting = type1_entries();
    for resources in malformed {
        let doc = open(&one_page(resources));
        let before = doc.page_shading_resources(0);
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_shading_resource(0, "New", &setting).is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_shading_resource(0, "GS").is_err(),
            "clear: {resources}"
        );
        assert!(edit.changes().is_empty());
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(before, saved.page_shading_resources(0));
    }
}
