//! Page XObject `/OC` optional content (§8.11, Table 97): reading variants,
//! malformed input and bounds.

use pdf2::{
    Dictionary, Document, MAX_XOBJECT_OC_DEPTH, MAX_XOBJECT_OC_ENTRIES, Object, ObjectId,
    PageXObjectOptionalContent, PdfString, XObjectOptionalContent,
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

fn stream(dict: &str, data: &str) -> String {
    format!(
        "<< /Length {} {dict} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes).expect("document opens")
}

fn single_page(resources: &str, extras: &[String]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << {resources} >> >>"
        ),
    ];
    objects.extend(extras.iter().cloned());
    pdf(&objects)
}

fn ocg(name: &str) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("OCG"));
    let mut text = PdfString::literal(Vec::new());
    text.set_text_value(name);
    dict.insert("Name", Object::String(text));
    dict
}

fn variant_fixture() -> Vec<u8> {
    single_page(
        "/XObject << /Img 4 0 R /Form 5 0 R /Alias 6 0 R \
         /DirectGroup << /Subtype /Form /BBox [0 0 1 1] /OC << /Type /OCG /Name (Direct) >> >> \
         /DirectMember << /Subtype /Form /OC << /Type /OCMD /OCGs [7 0 R] /P /AllOn >> >> \
         /Mixed << /Subtype /Image /OC [7 0 R << /Type /OCG /Name (G) >> << /OCGs [7 0 R] >>] >> \
         /NullOc << /Subtype /Image /OC null >> /Absent << /Subtype /Image >> \
         /Other << /Subtype /PS /OC 42 >> >> /Custom << /Keep true >>",
        &[
            stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
                 /ColorSpace /DeviceGray /OC 7 0 R",
                "x",
            ),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /OC 8 0 R",
                "q Q",
            ),
            "4 0 R".into(),
            "<< /Type /OCG /Name (Layer) >>".into(),
            "<< /Type /OCMD /OCGs [7 0 R] /P /AnyOn >>".into(),
        ],
    )
}

fn by_name<'a>(
    entries: &'a [PageXObjectOptionalContent],
    name: &str,
) -> &'a PageXObjectOptionalContent {
    entries
        .iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("missing entry {name}"))
}

#[test]
fn reads_reference_direct_and_array_variants() {
    let doc = open(&variant_fixture());
    let entries = doc.page_xobject_optional_content(0).expect("reads");
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        [
            "Img",
            "Form",
            "Alias",
            "DirectGroup",
            "DirectMember",
            "Mixed",
            "NullOc",
            "Absent"
        ]
    );

    let img = by_name(&entries, "Img");
    assert_eq!(img.object, Some(ObjectId::new(4, 0)));
    assert_eq!(
        img.optional_content,
        Some(XObjectOptionalContent::GroupReference(ObjectId::new(7, 0)))
    );

    let form = by_name(&entries, "Form");
    assert_eq!(form.object, Some(ObjectId::new(5, 0)));
    assert_eq!(
        form.optional_content,
        Some(XObjectOptionalContent::MembershipReference(ObjectId::new(
            8, 0
        )))
    );

    let alias = by_name(&entries, "Alias");
    assert_eq!(alias.object, Some(ObjectId::new(6, 0)));
    assert_eq!(
        alias.optional_content,
        Some(XObjectOptionalContent::GroupReference(ObjectId::new(7, 0))),
        "an indirect XObject entry resolves through aliases"
    );

    let direct_group = by_name(&entries, "DirectGroup");
    assert_eq!(direct_group.object, None);
    assert!(matches!(
        &direct_group.optional_content,
        Some(XObjectOptionalContent::Group(dict))
            if dict.get(b"Type").and_then(Object::as_name) == Some(&b"OCG"[..])
                && dict.get(b"Name").is_some()
    ));

    let direct_member = by_name(&entries, "DirectMember");
    assert_eq!(direct_member.object, None);
    assert!(matches!(
        &direct_member.optional_content,
        Some(XObjectOptionalContent::Membership(dict))
            if dict.get(b"P").and_then(Object::as_name) == Some(&b"AllOn"[..])
    ));

    let mixed = by_name(&entries, "Mixed");
    let mut inferred_membership = Dictionary::new();
    inferred_membership.insert(
        "OCGs",
        Object::Array(vec![Object::Reference(ObjectId::new(7, 0))]),
    );
    assert_eq!(
        mixed.optional_content,
        Some(XObjectOptionalContent::Array(vec![
            XObjectOptionalContent::GroupReference(ObjectId::new(7, 0)),
            XObjectOptionalContent::Group(ocg("G")),
            XObjectOptionalContent::Membership(inferred_membership),
        ]))
    );

    assert_eq!(by_name(&entries, "NullOc").optional_content, None);
    assert_eq!(by_name(&entries, "Absent").optional_content, None);
}

#[test]
fn skips_non_image_form_entries_and_empty_resources() {
    let doc = open(&single_page("/Font << >>", &[]));
    assert!(
        doc.page_xobject_optional_content(0)
            .expect("absent")
            .is_empty()
    );
    assert!(doc.page_xobject_optional_content(1).is_err());

    // An invalid /OC on a non-Image, non-Form XObject is not inspected.
    let doc = open(&single_page(
        "/XObject << /Proc << /Subtype /PS /OC 42 >> >>",
        &[],
    ));
    assert!(
        doc.page_xobject_optional_content(0)
            .expect("skips")
            .is_empty()
    );
}

#[test]
fn refuses_malformed_oc_values_and_resources() {
    let extras = &[
        "5 0 R".into(),                                // 4: alias to 5
        "4 0 R".into(),                                // 5: alias back to 4
        "<< /Type /Image >>".into(),                   // 6: not OCG or OCMD
        "<< /Type /Other >>".into(),                   // 7: not OCG or OCMD
        stream("/Type /XObject /Subtype /Image", "x"), // 8: stream target
        "<< /Type /OCG /Name (Valid) >>".into(),       // 9: valid OCG
    ];
    for oc in [
        "42",
        "(x)",
        "/Name",
        "[42]",
        "[null]",
        "99 0 R",
        "<< /Type /Bad >>",
        "6 0 R",
        "7 0 R",
        "8 0 R",
        "[6 0 R]",
        "[8 0 R]",
        "4 0 R",
        "[4 0 R]",
    ] {
        let doc = open(&single_page(
            &format!("/XObject << /Im << /Subtype /Image /OC {oc} >> >>"),
            extras,
        ));
        assert!(
            doc.page_xobject_optional_content(0).is_err(),
            "case {oc} should be refused"
        );
    }
    let valid = open(&single_page(
        "/XObject << /Im << /Subtype /Image /OC 9 0 R >> >>",
        extras,
    ));
    assert_eq!(
        by_name(
            &valid.page_xobject_optional_content(0).expect("reads"),
            "Im"
        )
        .optional_content,
        Some(XObjectOptionalContent::GroupReference(ObjectId::new(9, 0)))
    );

    for resources in ["/XObject 42", "/XObject << / 4 0 R >>"] {
        let doc = open(&single_page(resources, &[stream("/Subtype /Image", "x")]));
        assert!(doc.page_xobject_optional_content(0).is_err(), "{resources}");
    }
}

#[test]
fn enforces_array_depth_and_node_bounds() {
    let flat = |count: usize| -> String {
        let mut value = String::from("[");
        for _ in 0..count {
            value.push_str("4 0 R ");
        }
        value.push(']');
        value
    };
    let extras = &["<< /Type /OCG /Name (A) >>".into()];
    // One container node plus count reference nodes.
    let allowed = open(&single_page(
        &format!(
            "/XObject << /Im << /Subtype /Image /OC {} >> >>",
            flat(MAX_XOBJECT_OC_ENTRIES - 1)
        ),
        extras,
    ));
    assert_eq!(
        allowed
            .page_xobject_optional_content(0)
            .expect("within")
            .len(),
        1
    );
    let over = open(&single_page(
        &format!(
            "/XObject << /Im << /Subtype /Image /OC {} >> >>",
            flat(MAX_XOBJECT_OC_ENTRIES)
        ),
        extras,
    ));
    assert!(
        over.page_xobject_optional_content(0).is_err(),
        "nodes past the limit are refused"
    );

    let nested = |depth: usize| -> String {
        let mut value = String::from("4 0 R");
        for _ in 0..depth {
            value = format!("[{value}]");
        }
        value
    };
    let at_limit = open(&single_page(
        &format!(
            "/XObject << /Im << /Subtype /Image /OC {} >> >>",
            nested(MAX_XOBJECT_OC_DEPTH)
        ),
        extras,
    ));
    assert_eq!(
        at_limit
            .page_xobject_optional_content(0)
            .expect("at limit")
            .len(),
        1
    );
    let too_deep = open(&single_page(
        &format!(
            "/XObject << /Im << /Subtype /Image /OC {} >> >>",
            nested(MAX_XOBJECT_OC_DEPTH + 1)
        ),
        extras,
    ));
    assert!(
        too_deep.page_xobject_optional_content(0).is_err(),
        "arrays deeper than the limit are refused"
    );
}

#[test]
fn enforces_reference_depth_cycle_and_dictionary_bounds() {
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources \
         << /XObject << /Im << /Subtype /Image /OC 4 0 R >> >> >> >>"
            .into(),
    ];
    // References 4 -> 5 -> ... -> 36 -> OCG: 33 hops, one past the 32 cap.
    for next in 5..=36 {
        objects.push(format!("{next} 0 R"));
    }
    objects.push("<< /Type /OCG /Name (Deep) >>".into());
    let deep = open(&pdf(&objects));
    assert!(deep.page_xobject_optional_content(0).is_err());

    let mut entries = String::from("<< /Type /OCG /Name (Big)");
    for index in 0..MAX_XOBJECT_OC_ENTRIES {
        entries.push_str(&format!(" /K{index} 0"));
    }
    entries.push_str(" >>");
    let over = open(&single_page(
        &format!("/XObject << /Im << /Subtype /Image /OC {entries} >> >>"),
        &[],
    ));
    assert!(
        over.page_xobject_optional_content(0).is_err(),
        "an over-cap direct /OC dictionary is refused"
    );

    let cyclic = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources \
         << /XObject << /Im << /Subtype /Image /OC [4 0 R] >> >> >> >>"
            .into(),
        "5 0 R".into(),
        "4 0 R".into(),
    ]);
    let document = open(&cyclic);
    assert!(
        document.page_xobject_optional_content(0).is_err(),
        "reference cycles are refused"
    );
}
