//! Page `/Resources /XObject` Form XObject `/Ref` reference dictionaries
//! (§8.10.4, Table 97): reading and authoring.

use pdf2::{Document, FormXObjectReference, MutableDocument, Object, ObjectId};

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

fn form_stream(extra: &str, data: &str) -> String {
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} {extra} >>\n\
         stream\n{data}\nendstream",
        data.len()
    )
}

fn one_stream_page(stream: String) -> Document {
    open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject << /Fm 4 0 R >> >> >>"
            .into(),
        stream,
    ]))
}

#[test]
fn reads_form_xobject_references_with_indirect_objects() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources 4 0 R >>"
            .into(),
        "<< /XObject 5 0 R /ProcSet [/PDF] >>".into(),
        "<< /Fm 6 0 R /FsDict 7 0 R /Fallback 15 0 R /NoRef 8 0 R \
         /Img 9 0 R /NullRef 10 0 R /Alias 11 0 R /DictRef 12 0 R >>"
            .into(),
        form_stream(
            "/Ref << /F (other.pdf) /Page 0 /ID [(id1) <696432>] >>",
            "0 0 m",
        ),
        form_stream(
            "/Ref << /F << /F (fallback.pdf) /UF (unicode.pdf) /FS /URL >> \
             /Page 7 >>",
            "0 0 m",
        ),
        form_stream("", "0 0 m"),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 0 \
         /Ref 42 >>\nstream\n\nendstream"
            .into(),
        form_stream("/Ref null", "0 0 m"),
        "6 0 R".into(),
        form_stream("/Ref 13 0 R", "0 0 m"),
        "<< /F (indirect.pdf) /Page 3 /ID 14 0 R >>".into(),
        "[(a) (b)]".into(),
        form_stream(
            "/Ref << /F << /F (only-fallback.pdf) >> /Page 1 >>",
            "0 0 m",
        ),
    ]));
    let refs = doc
        .page_form_xobject_references(0)
        .expect("reads references");
    assert_eq!(refs.len(), 5);

    let fm = &refs[0];
    assert_eq!(fm.name, "Fm");
    assert_eq!(fm.object, Some(ObjectId::new(6, 0)));
    assert_eq!(fm.file, "other.pdf");
    assert_eq!(fm.page, 0);
    assert_eq!(fm.id, Some([b"id1".to_vec(), b"id2".to_vec()]));

    assert_eq!(refs[1].name, "FsDict");
    assert_eq!(refs[1].file, "unicode.pdf");
    assert_eq!(refs[1].page, 7);
    assert_eq!(refs[1].id, None);

    assert_eq!(refs[2].name, "Fallback");
    assert_eq!(refs[2].object, Some(ObjectId::new(15, 0)));
    assert_eq!(refs[2].file, "only-fallback.pdf");
    assert_eq!(refs[2].page, 1);

    let alias = &refs[3];
    assert_eq!(alias.name, "Alias");
    assert_eq!(alias.object, Some(ObjectId::new(6, 0)));
    assert_eq!(alias.file, "other.pdf");

    let dict_ref = &refs[4];
    assert_eq!(dict_ref.name, "DictRef");
    assert_eq!(dict_ref.object, Some(ObjectId::new(12, 0)));
    assert_eq!(dict_ref.file, "indirect.pdf");
    assert_eq!(dict_ref.page, 3);
    assert_eq!(dict_ref.id, Some([b"a".to_vec(), b"b".to_vec()]));

    assert!(doc.page_form_xobject_references(1).is_err());
}

#[test]
fn skips_pages_without_xobject_resources() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ]));
    assert!(
        doc.page_form_xobject_references(0)
            .expect("absent")
            .is_empty()
    );
}

#[test]
fn refuses_malformed_reference_shapes_and_bounds() {
    let bad = [
        "/Ref 42",
        "/Ref [<< /F (a.pdf) /Page 0 >>]",
        "/Ref << /Page 0 >>",
        "/Ref << /F () /Page 0 >>",
        "/Ref << /F (a.pdf) >>",
        "/Ref << /F (a.pdf) /Page -1 >>",
        "/Ref << /F (a.pdf) /Page (label) >>",
        "/Ref << /F (a.pdf) /Page 1.5 >>",
        "/Ref << /F 42 /Page 0 >>",
        "/Ref << /F << /FS /URL >> /Page 0 >>",
        "/Ref << /F << /UF 42 /F (u.pdf) >> /Page 0 >>",
        "/Ref << /F << /F 42 >> /Page 0 >>",
        "/Ref << /F (a.pdf) /Page 0 /ID 42 >>",
        "/Ref << /F (a.pdf) /Page 0 /ID [(one)] >>",
        "/Ref << /F (a.pdf) /Page 0 /ID [(one) 42] >>",
    ];
    for extra in bad {
        let doc = one_stream_page(form_stream(extra, "0 0 m"));
        assert!(doc.page_form_xobject_references(0).is_err(), "{extra}");
    }

    let long_file = "x".repeat(4097);
    let doc = one_stream_page(form_stream(
        &format!("/Ref << /F ({long_file}) /Page 0 >>"),
        "0 0 m",
    ));
    assert!(doc.page_form_xobject_references(0).is_err());

    let long_id = "y".repeat(65537);
    let doc = one_stream_page(form_stream(
        &format!("/Ref << /F (a.pdf) /Page 0 /ID [({long_id}) (b)] >>"),
        "0 0 m",
    ));
    assert!(doc.page_form_xobject_references(0).is_err());

    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject 42 >> >>"
            .into(),
    ]));
    assert!(doc.page_form_xobject_references(0).is_err());

    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject << / 4 0 R >> >> >>"
            .into(),
        form_stream("/Ref << /F (a.pdf) /Page 0 >>", "0 0 m"),
    ]));
    assert!(doc.page_form_xobject_references(0).is_err());
}

#[test]
fn set_update_and_clear_preserve_stream_and_page_resources() {
    let original = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject << /Fm 5 0 R /Img 6 0 R >> \
         /ProcSet [/PDF /Text] /ExtGState << /GS << /CA 0.5 >> >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject << /Other 5 0 R >> >> >>"
            .into(),
        form_stream("/Custom (keep)", "0 0 m S"),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 0 >>\n\
         stream\n\nendstream"
            .into(),
    ]);
    let before_page = open(&original);
    let before_resources = before_page.page(0).expect("page").resources.clone();
    let mut edit = MutableDocument::new(before_page);
    edit.set_page_form_xobject_reference(
        0,
        "Fm",
        Some(&FormXObjectReference::new(
            "ext.pdf",
            2,
            Some([b"one".to_vec(), b"two".to_vec()]),
        )),
    )
    .expect("sets reference");
    assert_eq!(edit.changes().len(), 1);
    assert_eq!(edit.changes().keys().next(), Some(&ObjectId::new(5, 0)));

    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.page(0).expect("page").resources,
        before_resources,
        "page resources stay unchanged"
    );
    let Object::Stream(stream) = saved.get_object(ObjectId::new(5, 0)).expect("stream") else {
        panic!("stream object");
    };
    assert_eq!(stream.data(), b"0 0 m S");
    assert_eq!(
        stream.dict().get(b"BBox"),
        Some(&Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(10),
            Object::Integer(10),
        ]))
    );
    assert_eq!(
        stream.dict().get(b"Custom"),
        Some(&Object::String(pdf2::PdfString::literal("keep")))
    );
    let refs = saved.page_form_xobject_references(0).expect("reads back");
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].name, "Fm");
    assert_eq!(refs[0].object, Some(ObjectId::new(5, 0)));
    assert_eq!(refs[0].file, "ext.pdf");
    assert_eq!(refs[0].page, 2);
    assert_eq!(refs[0].id, Some([b"one".to_vec(), b"two".to_vec()]));
    // Updating through a reference read from the page ignores name/object metadata.
    let mut edit = MutableDocument::new(saved);
    let mut next = refs.into_iter().next().expect("reference");
    next.file = "next.pdf".into();
    next.page = 9;
    next.id = None;
    edit.set_page_form_xobject_reference(0, "Fm", Some(&next))
        .expect("updates reference");
    let saved = open(&edit.save_incremental().expect("saves"));
    let refs = saved
        .page_form_xobject_references(0)
        .expect("reads updated");
    assert_eq!(refs[0].file, "next.pdf");
    assert_eq!(refs[0].page, 9);
    assert_eq!(refs[0].id, None);

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_form_xobject_reference(0, "Fm")
        .expect("clears reference");
    let saved = open(&edit.save_incremental().expect("saves"));
    let Object::Stream(stream) = saved.get_object(ObjectId::new(5, 0)).expect("stream") else {
        panic!("stream object");
    };
    assert_eq!(stream.data(), b"0 0 m S");
    assert!(stream.dict().get(b"Ref").is_none());
    assert!(stream.dict().get(b"BBox").is_some());
    assert!(stream.dict().get(b"Custom").is_some());
    assert!(
        saved
            .page_form_xobject_references(0)
            .expect("cleared")
            .is_empty()
    );
    assert_eq!(
        saved.page(0).expect("page").resources,
        before_resources,
        "clearing leaves page resources unchanged"
    );
}

#[test]
fn set_and_clear_handle_indirect_resource_maps_and_absent_entries() {
    let original = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources 4 0 R >>"
            .into(),
        "<< /XObject 5 0 R /ProcSet [/PDF] >>".into(),
        "<< /Fm 6 0 R /Alias 7 0 R >>".into(),
        form_stream("", "0 0 m"),
        "6 0 R".into(),
    ]);
    let doc = open(&original);
    let resources = doc.get_object(ObjectId::new(4, 0)).expect("resources");
    let map = doc.get_object(ObjectId::new(5, 0)).expect("map");
    let mut edit = MutableDocument::new(doc);
    edit.set_page_form_xobject_reference(
        0,
        "Alias",
        Some(&FormXObjectReference::new("alias.pdf", 4, None)),
    )
    .expect("sets through alias");
    assert_eq!(edit.changes().len(), 1);
    assert_eq!(edit.changes().keys().next(), Some(&ObjectId::new(6, 0)));
    let saved = open(&edit.save_incremental().expect("saves"));
    assert_eq!(
        saved.get_object(ObjectId::new(4, 0)).expect("resources"),
        resources
    );
    assert_eq!(saved.get_object(ObjectId::new(5, 0)).expect("map"), map);
    let refs = saved.page_form_xobject_references(0).expect("reads");
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].name, "Fm");
    assert_eq!(refs[1].name, "Alias");
    assert_eq!(refs[1].file, "alias.pdf");
    assert_eq!(refs[1].page, 4);

    let mut edit = MutableDocument::new(saved);
    edit.set_page_form_xobject_reference(0, "Fm", None)
        .expect("sets none");
    let saved = open(&edit.save_incremental().expect("saves"));
    assert!(
        saved
            .page_form_xobject_references(0)
            .expect("shared stream cleared")
            .is_empty()
    );

    let mut edit = MutableDocument::new(saved);
    edit.clear_page_form_xobject_reference(0, "Missing")
        .expect("absent resource is a no-op");
    assert!(edit.changes().is_empty());
    edit.clear_page_form_xobject_reference(0, "Fm")
        .expect("already absent ref is a no-op");
    assert!(edit.changes().is_empty());
    edit.clear_page_form_xobject_reference(0, "Alias")
        .expect("alias of absent ref is a no-op");
    assert!(edit.changes().is_empty());
}

#[test]
fn refuses_invalid_authoring_before_mutating() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject << /Fm 5 0 R /Img 6 0 R /Bad 7 0 R >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /XObject 42 >> >>"
            .into(),
        form_stream("", "0 0 m"),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 0 >>\n\
         stream\n\nendstream"
            .into(),
        form_stream("/Ref 42", "0 0 m"),
    ]));
    let base = doc;
    let mut edit = MutableDocument::new(base);
    assert!(edit.changes().is_empty());
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "Fm",
            Some(&FormXObjectReference::new("", 0, None))
        )
        .is_err()
    );
    let long_file = "x".repeat(4097);
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "Fm",
            Some(&FormXObjectReference::new(long_file, 0, None))
        )
        .is_err()
    );
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "Fm",
            Some(&FormXObjectReference::new("a.pdf", -1, None))
        )
        .is_err()
    );
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "Fm",
            Some(&FormXObjectReference::new(
                "a.pdf",
                0,
                Some([vec![0; 65_537], Vec::new()])
            ))
        )
        .is_err()
    );
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "Missing",
            Some(&FormXObjectReference::new("a.pdf", 0, None))
        )
        .is_err()
    );
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "",
            Some(&FormXObjectReference::new("a.pdf", 0, None))
        )
        .is_err()
    );
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "Img",
            Some(&FormXObjectReference::new("a.pdf", 0, None))
        )
        .is_err()
    );
    assert!(
        edit.set_page_form_xobject_reference(
            0,
            "Bad",
            Some(&FormXObjectReference::new("a.pdf", 0, None))
        )
        .is_err()
    );
    assert!(edit.clear_page_form_xobject_reference(0, "Bad").is_err());
    assert!(edit.clear_page_form_xobject_reference(0, "Img").is_err());
    assert!(edit.clear_page_form_xobject_reference(1, "Fm").is_err());
    assert!(
        edit.set_page_form_xobject_reference(
            1,
            "Fm",
            Some(&FormXObjectReference::new("a.pdf", 0, None))
        )
        .is_err()
    );
    assert!(
        edit.set_page_form_xobject_reference(
            2,
            "Fm",
            Some(&FormXObjectReference::new("a.pdf", 0, None))
        )
        .is_err()
    );
    assert!(edit.clear_page_form_xobject_reference(2, "Fm").is_err());
    assert!(
        edit.changes().is_empty(),
        "refusals leave the overlay unchanged"
    );

    let saved = open(&edit.save_incremental().expect("saves"));
    let Object::Stream(stream) = saved.get_object(ObjectId::new(5, 0)).expect("stream") else {
        panic!("stream object");
    };
    assert!(stream.dict().get(b"Ref").is_none());
    let Object::Stream(bad) = saved.get_object(ObjectId::new(7, 0)).expect("stream") else {
        panic!("stream object");
    };
    assert_eq!(bad.dict().get(b"Ref"), Some(&Object::Integer(42)));
}
