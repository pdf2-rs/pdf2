//! Form and PostScript XObject dictionary detail reads (§8.10.2).

use pdf2::{
    Document, FormXObjectReference, FormXObjectResources, ObjectId, PageGroup,
    PostScriptXObjectDetail, Rect, XObjectDetail,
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

fn stream(dict: &str, data: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

fn form_extra(extra: &str) -> String {
    stream(&format!("/Type /XObject /Subtype /Form {extra}"), "0 0 m")
}

fn one_xobject_page(xobject: String) -> Document {
    open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject << /Fm 4 0 R >> >> >>"
            .into(),
        xobject,
    ]))
}

#[test]
fn reads_form_and_postscript_details_in_resource_order() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources 4 0 R >>"
            .into(),
        "<< /XObject 5 0 R /ProcSet [/PDF] >>".into(),
        "<< /Fm 6 0 R /Img 10 0 R /PS0 11 0 R /Alias 12 0 R \
         /Bad 42 /Null 13 0 R /Other 14 0 R >>"
            .into(),
        stream(
            "/Type /XObject /Subtype /Form /FormType 1 \
             /BBox [10 20 0 5] /Matrix [2 0 0 3 4 5] \
             /Resources << /ExtGState << /GS1 1 >> \
             /ColorSpace << /CS1 [/DeviceRGB] /CS2 /DeviceGray >> \
             /Pattern << /P1 1 >> /Shading << /Sh1 1 >> \
             /XObject << /X1 1 >> /Font << /F1 1 >> \
             /Properties << /Pr1 1 >> /ProcSet [/PDF] >> \
             /Group << /Type /Group /S /Transparency /CS /DeviceRGB \
             /I true /K false >> \
             /Ref 9 0 R /Metadata 7 0 R \
             /PieceInfo << /App << /Private << >> >> >> \
             /LastModified (D:20240102030405Z) /StructParent 3 /StructParents 4 \
             /OPI << /Type /OPI /Version 1.3 >> /OC 8 0 R /Name /MyForm",
            "0 0 m",
        ),
        "<< /Length 0 >>\nstream\n\nendstream".into(),
        "<< /Type /OCG /Name (Layer) >>".into(),
        "<< /F (other.pdf) /Page 2 /ID [(a) <62>] >>".into(),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 0 >>\n\
         stream\n\nendstream"
            .into(),
        stream("/Type /XObject /Subtype /PS /Level1 true", ""),
        "6 0 R".into(),
        "null".into(),
        stream("/Type /XObject /Subtype /Foo", ""),
    ]));
    let details = doc.page_xobject_details(0).expect("reads details");
    assert_eq!(
        details.len(),
        3,
        "image, number, null and other are skipped"
    );

    let XObjectDetail::Form(form) = &details[0] else {
        panic!("first entry is a Form XObject");
    };
    assert_eq!(form.name, "Fm");
    assert_eq!(form.object, Some(ObjectId::new(6, 0)));
    assert_eq!(form.object_type.as_deref(), Some("XObject"));
    assert_eq!(form.form_type, Some(1));
    assert_eq!(form.bbox, Some(Rect::new(0.0, 5.0, 10.0, 20.0)));
    assert_eq!(form.matrix, [2.0, 0.0, 0.0, 3.0, 4.0, 5.0]);
    assert_eq!(
        form.resources,
        Some(FormXObjectResources {
            entries: 8,
            ext_gstates: 1,
            color_spaces: 2,
            patterns: 1,
            shadings: 1,
            xobjects: 1,
            fonts: 1,
            properties: 1,
        })
    );
    assert_eq!(
        form.group,
        Some(PageGroup {
            color_space: Some("DeviceRGB".into()),
            isolated: true,
            knockout: false,
        })
    );
    assert_eq!(
        form.reference,
        Some(FormXObjectReference {
            name: "Fm".into(),
            object: Some(ObjectId::new(6, 0)),
            file: "other.pdf".into(),
            page: 2,
            id: Some([b"a".to_vec(), b"b".to_vec()]),
        })
    );
    assert!(form.has_metadata);
    assert!(form.has_piece_info);
    let date = form.last_modified.expect("date");
    assert_eq!((date.year, date.month, date.day), (2024, 1, 2));
    assert_eq!((date.hour, date.minute, date.second), (3, 4, 5));
    assert_eq!(form.struct_parent, Some(3));
    assert_eq!(form.struct_parents, Some(4));
    assert!(form.has_opi);
    assert_eq!(form.oc, Some(ObjectId::new(8, 0)));
    assert_eq!(form.xobject_name.as_deref(), Some("MyForm"));

    let XObjectDetail::PostScript(ps) = &details[1] else {
        panic!("second entry is a PostScript XObject");
    };
    assert_eq!(
        ps,
        &PostScriptXObjectDetail {
            name: "PS0".into(),
            object: Some(ObjectId::new(11, 0)),
            object_type: Some("XObject".into()),
            level1: Some(true),
        }
    );

    let XObjectDetail::Form(alias) = &details[2] else {
        panic!("alias resolves to the same Form XObject");
    };
    assert_eq!(alias.name, "Alias");
    assert_eq!(alias.object, Some(ObjectId::new(6, 0)));
    assert_eq!(alias.form_type, Some(1));
    assert_eq!(
        alias.reference.as_ref().map(|reference| &reference.name),
        Some(&"Alias".to_string())
    );

    let empty = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]));
    assert!(empty.page_xobject_details(0).expect("absent").is_empty());
    assert!(empty.page_xobject_details(1).is_err());
}

#[test]
fn treats_null_form_and_postscript_entries_as_absent() {
    let doc = one_xobject_page(form_extra(
        "/Type null /FormType null /BBox null /Matrix null /Resources null \
         /Group null /Ref null /Metadata null /PieceInfo null /LastModified null \
         /StructParent null /StructParents null /OPI null /OC null /Name null",
    ));
    let details = doc.page_xobject_details(0).expect("reads");
    let XObjectDetail::Form(form) = &details[0] else {
        panic!("Form XObject");
    };
    assert_eq!(form.object_type, None);
    assert_eq!(form.form_type, None);
    assert_eq!(form.bbox, None);
    assert_eq!(form.matrix, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!(form.resources, None);
    assert_eq!(form.group, None);
    assert_eq!(form.reference, None);
    assert!(!form.has_metadata);
    assert!(!form.has_piece_info);
    assert_eq!(form.last_modified, None);
    assert_eq!(form.struct_parent, None);
    assert_eq!(form.struct_parents, None);
    assert!(!form.has_opi);
    assert_eq!(form.oc, None);
    assert_eq!(form.xobject_name, None);

    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject << /P1 4 0 R /P2 5 0 R >> >> >>"
            .into(),
        stream("/Type null /Subtype /PS /Level1 null", ""),
        stream("/Type /XObject /Subtype /PS /Level1 false", ""),
    ]));
    let details = doc.page_xobject_details(0).expect("reads");
    assert_eq!(
        details[0],
        XObjectDetail::PostScript(PostScriptXObjectDetail {
            name: "P1".into(),
            object: Some(ObjectId::new(4, 0)),
            object_type: None,
            level1: None,
        })
    );
    assert_eq!(
        details[1],
        XObjectDetail::PostScript(PostScriptXObjectDetail {
            name: "P2".into(),
            object: Some(ObjectId::new(5, 0)),
            object_type: Some("XObject".into()),
            level1: Some(false),
        })
    );
}

#[test]
fn refuses_malformed_form_and_postscript_entries() {
    let bad_forms = [
        "/Type 42",
        "/FormType 2",
        "/FormType /One",
        "/BBox 5",
        "/BBox [0 0 10]",
        "/BBox [0 0 10 (ten)]",
        "/Matrix 5",
        "/Matrix [1 0 0 1 0]",
        "/Matrix [1 0 0 1 0 (six)]",
        "/Resources 42",
        "/Resources << /Font 42 >>",
        "/Group 42",
        "/Group << /I true >>",
        "/Group << /S /Luminosity >>",
        "/Group << /S /Transparency /CS 42 >>",
        "/Group << /S /Transparency /CS / >>",
        "/Group << /S /Transparency /I 1 >>",
        "/Ref 42",
        "/Ref << /F (a.pdf) >>",
        "/Metadata 42",
        "/PieceInfo 42",
        "/OPI 42",
        "/LastModified 42",
        "/LastModified (not a date)",
        "/StructParent -1",
        "/StructParent (x)",
        "/StructParents -2",
        "/OC << /Type /OCG >>",
        "/Name 42",
    ];
    for extra in bad_forms {
        let doc = one_xobject_page(form_extra(extra));
        assert!(doc.page_xobject_details(0).is_err(), "{extra}");
    }
    let bad_ps = ["/Type 42", "/Level1 1", "/Level1 /Yes"];
    for extra in bad_ps {
        let doc = open(&pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << /XObject << /PS 4 0 R >> >> >>"
                .into(),
            stream(&format!("/Type /XObject /Subtype /PS {extra}"), ""),
        ]));
        assert!(doc.page_xobject_details(0).is_err(), "{extra}");
    }

    let bad_resources = ["/XObject 42", "/XObject << / 4 0 R >>"];
    for resources in bad_resources {
        let doc = open(&pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                 /Resources << {resources} >> >>"
            ),
            form_extra(""),
        ]));
        assert!(doc.page_xobject_details(0).is_err(), "{resources}");
    }
}

#[test]
fn refuses_oversized_resource_and_dictionary_caps() {
    let mut entries = String::new();
    for index in 0..=4096 {
        entries.push_str(&format!("/F{index} 4 0 R "));
    }
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << /XObject << {entries} >> >> >>"
        ),
        form_extra(""),
    ]));
    assert!(doc.page_xobject_details(0).is_err());

    let mut extra = String::new();
    for index in 0..=4096 {
        extra.push_str(&format!("/K{index} {index} "));
    }
    let doc = one_xobject_page(form_extra(&extra));
    assert!(doc.page_xobject_details(0).is_err());

    let mut fonts = String::new();
    for index in 0..=4096 {
        fonts.push_str(&format!("/F{index} {index} "));
    }
    let doc = one_xobject_page(form_extra(&format!("/Resources << /Font << {fonts} >> >>")));
    assert!(doc.page_xobject_details(0).is_err());
}
