//! Page `/Resources /ColorSpace` default device colour-space entries
//! `/DefaultGray`, `/DefaultRGB` and `/DefaultCMYK` (§8.6.5.6 Table 74):
//! reading and authoring.

use pdf2::{
    Dictionary, Document, MutableDocument, Object, ObjectId, PageDefaultColorSpaceEntry,
    PageDefaultColorSpaces,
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
             /Resources << {resources} >> /Keep true >>"
        ),
    ])
}

fn entry(color_space: Object) -> PageDefaultColorSpaceEntry {
    PageDefaultColorSpaceEntry {
        object_id: None,
        color_space,
    }
}

fn defaults(
    gray: Option<Object>,
    rgb: Option<Object>,
    cmyk: Option<Object>,
) -> PageDefaultColorSpaces {
    PageDefaultColorSpaces {
        gray: gray.map(entry),
        rgb: rgb.map(entry),
        cmyk: cmyk.map(entry),
    }
}

fn color_space_map(doc: &Document, index: usize) -> Option<Dictionary> {
    let resources = doc.page(index).expect("page").resources?;
    match resources.get(b"ColorSpace")? {
        Object::Dictionary(map) => Some(map.clone()),
        Object::Reference(id) => doc.get_object(*id).expect("map").as_dict().cloned(),
        _ => None,
    }
}

#[test]
fn reads_defaults_and_resolves_indirect_entries() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /ColorSpace 6 0 R /ProcSet [/PDF] >>".into(),
        "<< /CS1 [/ICCBased 9 0 R] /DefaultGray /DeviceGray \
         /DefaultRGB 7 0 R /DefaultCMYK [/ICCBased 9 0 R] /Other 8 0 R >>"
            .into(),
        "[/CalRGB << /WhitePoint [0.9505 1 1.089] >>]".into(),
        "/DeviceRGB".into(),
        "<< /N 3 >>".into(),
    ]));
    let read = doc.page_default_color_spaces(0).expect("reads defaults");
    let gray = read.gray.expect("DefaultGray");
    assert_eq!(gray.object_id, None);
    assert_eq!(gray.color_space, Object::name("DeviceGray"));
    let rgb = read.rgb.expect("DefaultRGB");
    assert_eq!(rgb.object_id, Some(ObjectId::new(7, 0)));
    assert!(matches!(rgb.color_space, Object::Array(_)));
    let cmyk = read.cmyk.expect("DefaultCMYK");
    assert_eq!(cmyk.object_id, None);
    assert_eq!(
        cmyk.color_space,
        Object::Array(vec![
            Object::name("ICCBased"),
            Object::Reference(ObjectId::new(9, 0)),
        ])
    );
    assert_eq!(
        doc.page_default_color_spaces(1).expect("empty page"),
        PageDefaultColorSpaces::default()
    );
    assert!(doc.page_default_color_spaces(2).is_err());
}

#[test]
fn reads_inherited_resources_and_treats_null_as_absent() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << \
         /ColorSpace << /DefaultGray /DeviceGray /DefaultRGB null /DefaultCMYK 4 0 R >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "null".into(),
    ]));
    let read = doc.page_default_color_spaces(0).expect("inherited");
    assert_eq!(
        read.gray.expect("gray").color_space,
        Object::name("DeviceGray")
    );
    assert!(read.rgb.is_none());
    assert!(read.cmyk.is_none());
}

#[test]
fn refuses_malformed_defaults_and_bounds() {
    let bad = [
        "/ColorSpace 42",
        "/ColorSpace << /DefaultGray 42 >>",
        "/ColorSpace << /DefaultGray true >>",
        "/ColorSpace << /DefaultGray (DeviceGray) >>",
        "/ColorSpace << /DefaultRGB / >>",
        "/ColorSpace << /DefaultGray [] >>",
        "/ColorSpace << /DefaultGray [42] >>",
        "/ColorSpace << /DefaultGray [/DeviceGray] /Other 1 >>",
        "/ColorSpace << /CS1 /DeviceRGB /DefaultCMYK << >> >>",
    ];
    for resources in bad {
        assert!(
            open(&one_page(resources))
                .page_default_color_spaces(0)
                .is_err(),
            "{resources}"
        );
    }
    let long_name = format!("/{}", "x".repeat(4097));
    assert!(
        open(&one_page(&format!(
            "/ColorSpace << /DefaultGray {long_name} >>"
        )))
        .page_default_color_spaces(0)
        .is_err()
    );
    assert!(
        open(&one_page(&format!(
            "/ColorSpace << {long_name} /DeviceRGB >>"
        )))
        .page_default_color_spaces(0)
        .is_err()
    );
    let entries = (0..=4096)
        .map(|i| format!("/C{i} /DeviceRGB"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        open(&one_page(&format!("/ColorSpace << {entries} >>")))
            .page_default_color_spaces(0)
            .expect_err("4097 map entries exceed the cap")
            .to_string()
            .contains("4096")
    );
    let array = format!("[/DeviceRGB {}]", "1 ".repeat(4096));
    assert!(
        open(&one_page(&format!("/ColorSpace << /DefaultRGB {array} >>")))
            .page_default_color_spaces(0)
            .is_err()
    );
    let cyclic = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 4 0 R >>".into(),
        "<< /ColorSpace 5 0 R >>".into(),
        "5 0 R".into(),
    ]));
    assert!(cyclic.page_default_color_spaces(0).is_err());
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
        "<< /ColorSpace << /CS1 [/ICCBased 6 0 R] /DefaultGray /DeviceGray >> \
         /Font << /F1 7 0 R >> >>"
            .into(),
        "<< /N 3 >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ]));
    let cs1 = color_space_map(&doc, 0)
        .expect("map")
        .get(b"CS1")
        .cloned()
        .expect("CS1");
    let mut edit = MutableDocument::new(doc);
    let set = defaults(
        Some(Object::name("DeviceGray")),
        Some(Object::Array(vec![
            Object::name("CalRGB"),
            Object::Dictionary(Dictionary::new()),
        ])),
        Some(Object::Array(vec![
            Object::name("ICCBased"),
            Object::Reference(ObjectId::new(6, 0)),
        ])),
    );
    edit.set_page_default_color_spaces(0, &set)
        .expect("sets defaults");
    let saved = open(&edit.save_incremental().expect("saves"));
    let read = saved.page_default_color_spaces(0).expect("reads page 0");
    assert_eq!(read, set);
    let map = color_space_map(&saved, 0).expect("map");
    assert_eq!(map.get(b"CS1").cloned(), Some(cs1.clone()));
    assert_eq!(map.get(b"DefaultGray"), Some(&Object::name("DeviceGray")));
    // The second page still shares the untouched original resources.
    let shared = saved.page_default_color_spaces(1).expect("page 1");
    assert!(shared.gray.is_some());
    assert!(shared.rgb.is_none());
    assert!(shared.cmyk.is_none());
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(resources.get(b"Font").is_some());
    let page = saved.page(0).expect("page");
    let page_dict = saved
        .get_object(page.id.expect("indirect page"))
        .expect("page object");
    assert!(
        page_dict
            .as_dict()
            .expect("dict")
            .get(b"CustomKey")
            .is_some()
    );

    let mut edit = MutableDocument::new(saved);
    edit.set_page_default_color_spaces(0, &defaults(Some(Object::name("DeviceGray")), None, None))
        .expect("removes rgb and cmyk");
    let saved = open(&edit.save_incremental().expect("saves"));
    let map = color_space_map(&saved, 0).expect("map");
    assert!(map.get(b"DefaultRGB").is_none());
    assert!(map.get(b"DefaultCMYK").is_none());
    assert_eq!(map.get(b"CS1").cloned(), Some(cs1.clone()));

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_default_color_spaces(0).expect("clears");
    let saved = open(&edit.save_incremental().expect("saves"));
    let map = color_space_map(&saved, 0).expect("map");
    assert!(map.get(b"DefaultGray").is_none());
    assert_eq!(map.get(b"CS1").cloned(), Some(cs1));
    // Clearing again is idempotent.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_default_color_spaces(0)
        .expect("idempotent clear");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(
        saved
            .page_default_color_spaces(0)
            .expect("reads")
            .gray
            .is_none()
    );
    assert_eq!(color_space_map(&saved, 0).expect("map").len(), 1);
    assert!(saved.page(1).expect("page 1").resources.is_some());
}

#[test]
fn creates_missing_resources_and_removes_emptied_color_space() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_default_color_spaces(0, &defaults(Some(Object::name("DeviceGray")), None, None))
        .expect("creates resources");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(
        saved
            .page_default_color_spaces(0)
            .expect("reads")
            .gray
            .is_some()
    );
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_default_color_spaces(0)
        .expect("removes default");
    let saved = open(&edit.save_incremental().expect("saves"));
    let resources = saved.page(0).expect("page").resources.expect("resources");
    assert!(!resources.contains_key(b"ColorSpace"));
    assert!(
        saved
            .page_default_color_spaces(0)
            .expect("reads")
            .gray
            .is_none()
    );
    // Clearing an absent map is a no-op.
    let mut edit = MutableDocument::new(saved);
    edit.clear_page_default_color_spaces(0)
        .expect("absent clear succeeds");
    assert!(edit.changes().is_empty());
}

#[test]
fn indirect_color_space_resource_is_copied_page_locally() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 5 0 R >>".into(),
        "<< /ColorSpace 6 0 R /ProcSet [/PDF] >>".into(),
        "<< /CS1 /DeviceRGB >>".into(),
    ]));
    let mut edit = MutableDocument::new(doc);
    edit.set_page_default_color_spaces(
        0,
        &defaults(
            Some(Object::name("DeviceGray")),
            Some(Object::name("DeviceRGB")),
            None,
        ),
    )
    .expect("sets");
    let saved = open(&edit.save_incremental().expect("saves"));
    let map = color_space_map(&saved, 0).expect("map");
    assert!(map.get(b"CS1").is_some());
    assert!(map.get(b"DefaultGray").is_some());
    let shared = saved
        .get_object(ObjectId::new(6, 0))
        .expect("shared object");
    let shared = shared.as_dict().expect("dict");
    assert!(!shared.contains_key(b"DefaultGray"));
    assert!(
        saved
            .page_default_color_spaces(1)
            .expect("page 1")
            .gray
            .is_none()
    );
    assert!(
        saved
            .page_default_color_spaces(0)
            .expect("page 0")
            .rgb
            .is_some()
    );
}

#[test]
fn authoring_validates_and_refuses_atomically() {
    let doc = open(&one_page("/ColorSpace << /CS1 /DeviceRGB >>"));
    let before = doc.page_default_color_spaces(0).expect("reads");
    let long_name = "x".repeat(4097);
    let mut nested = Object::name("DeviceRGB");
    for _ in 0..40 {
        nested = Object::Array(vec![Object::name("DeviceRGB"), nested]);
    }
    let over_array = Object::Array(
        core::iter::once(Object::name("DeviceRGB"))
            .chain(core::iter::repeat_n(Object::Integer(1), 4096))
            .collect(),
    );
    let invalid = [
        Object::Integer(1),
        Object::Null,
        Object::Dictionary(Dictionary::new()),
        Object::name(""),
        Object::name(long_name),
        Object::Array(Vec::new()),
        Object::Array(vec![Object::Integer(1)]),
        Object::Array(vec![Object::name("")]),
        over_array,
        nested,
    ];
    for value in invalid {
        let mut edit = MutableDocument::new(open(&one_page("/ColorSpace << /CS1 /DeviceRGB >>")));
        assert!(
            edit.set_page_default_color_spaces(
                0,
                &defaults(Some(value.clone()), Some(Object::name("DeviceRGB")), None),
            )
            .is_err(),
            "{value:?}"
        );
        assert!(edit.changes().is_empty(), "{value:?}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(
            saved.page_default_color_spaces(0).expect("reads"),
            before,
            "{value:?}"
        );
    }
}

#[test]
fn authoring_refuses_malformed_existing_maps_and_over_cap() {
    let malformed = [
        "/ColorSpace 42",
        "/ColorSpace << /DefaultGray 42 >>",
        "/ColorSpace << /CS1 [] >>",
        "/ColorSpace << /CS1 [42] >>",
    ];
    for resources in malformed {
        let doc = open(&one_page(resources));
        let before = doc.page_default_color_spaces(0).ok();
        let mut edit = MutableDocument::new(doc);
        assert!(
            edit.set_page_default_color_spaces(
                0,
                &defaults(Some(Object::name("DeviceGray")), None, None)
            )
            .is_err(),
            "set: {resources}"
        );
        assert!(
            edit.clear_page_default_color_spaces(0).is_err(),
            "clear: {resources}"
        );
        assert!(edit.changes().is_empty(), "{resources}");
        let saved = open(&edit.save_incremental().expect("saves"));
        assert_eq!(saved.page_default_color_spaces(0).ok(), before);
    }
    let entries = (0..4096)
        .map(|i| format!("/C{i} /DeviceRGB"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut full = MutableDocument::new(open(&one_page(&format!("/ColorSpace << {entries} >>"))));
    assert!(
        full.set_page_default_color_spaces(
            0,
            &defaults(Some(Object::name("DeviceGray")), None, None)
        )
        .expect_err("4097 entries exceed the cap")
        .to_string()
        .contains("4096")
    );
    assert!(full.changes().is_empty());
    full.clear_page_default_color_spaces(0)
        .expect("absent defaults clear");
    assert!(full.changes().is_empty());
}

#[test]
fn direct_page_and_out_of_range_are_refused() {
    let direct = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [<< /Type /Page /Parent 2 0 R \
         /MediaBox [0 0 10 10] >>] /Count 1 >>"
            .into(),
    ]));
    assert_eq!(
        direct.page_default_color_spaces(0).expect("reads"),
        PageDefaultColorSpaces::default()
    );
    let mut edit = MutableDocument::new(direct);
    assert!(
        edit.set_page_default_color_spaces(
            0,
            &defaults(Some(Object::name("DeviceGray")), None, None)
        )
        .is_err()
    );
    assert!(edit.clear_page_default_color_spaces(0).is_err());
    assert!(edit.changes().is_empty());
    let doc = open(&one_page("/ColorSpace << /CS1 /DeviceRGB >>"));
    let mut edit = MutableDocument::new(doc);
    assert!(
        edit.set_page_default_color_spaces(
            1,
            &defaults(Some(Object::name("DeviceGray")), None, None)
        )
        .is_err()
    );
    assert!(edit.clear_page_default_color_spaces(1).is_err());
}
