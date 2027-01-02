//! OPI dictionary detail reads (§14.11.7 Tables 369/370, 406/407).

use pdf2::{
    Document, ObjectId, OpiDetail, OpiImageDetail, OpiProxyDetail, OpiResourceDetail, Rect,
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

fn image_opi(extra: &str) -> String {
    stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 \
             /ColorSpace /DeviceGray /BitsPerComponent 8 {extra}"
        ),
        "",
    )
}

fn form_opi(extra: &str) -> String {
    stream(&format!("/Type /XObject /Subtype /Form {extra}"), "0 0 m")
}

/// A one-page document whose `/Resources /XObject` dictionary maps `resources`
/// and whose remaining objects start at object 4.
fn document(resources: &str, objects: &[String]) -> Document {
    let mut all = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << /XObject << {resources} >> >> >>"
        ),
    ];
    all.extend(objects.iter().cloned());
    open(&pdf(&all))
}

#[test]
fn reads_image_and_form_opi_details_in_resource_order() {
    let doc = document(
        "/Im 4 0 R /Fm 5 0 R /Plain 6 0 R /Null 7 0 R /PS 8 0 R /Num 9",
        &[
            image_opi("/OPI 10 0 R"),
            form_opi("/OPI << /Type /OPI /Version 2.0 /F (proxy.pdf) >>"),
            image_opi(""),
            form_opi("/OPI null"),
            stream("/Type /XObject /Subtype /PS /Level1 true", ""),
            "42".into(),
            "<< /Type /OPI /Version 1.3 /F 11 0 R /ID <0102> /Comments (hello) \
             /Size [100 200] /CropRect [0 0 10 20] /CropFixed [0.5 1.5 2.5 3.5] \
             /Position [1 2] /Resolution [72 72] /ColorType /Spot /Color [0.1 0.2] \
             /Tint 0.5 /Overprint true /ImageType [1 2] /Transparency false >>"
                .into(),
            "<< /UF (proxy-full.pdf) >>".into(),
        ],
    );
    let details = doc.page_opi_details(0).expect("reads details");
    assert_eq!(
        details.len(),
        2,
        "plain, null, PostScript and number entries are skipped"
    );

    let OpiResourceDetail::Image(image) = &details[0] else {
        panic!("first entry is an image XObject");
    };
    assert_eq!(image.name, "Im");
    assert_eq!(image.object, Some(ObjectId::new(4, 0)));
    assert_eq!(
        image.detail,
        OpiDetail {
            version: 1.3,
            file: "proxy-full.pdf".into(),
            id: Some(vec![0x01, 0x02]),
            comments: Some("hello".into()),
            size: Some([100.0, 200.0]),
            crop: Some(Rect::new(0.0, 0.0, 10.0, 20.0)),
            crop_fixed: Some(Rect::new(0.5, 1.5, 2.5, 3.5)),
            position: Some([1.0, 2.0]),
            resolution: Some([72.0, 72.0]),
            color_type: Some("Spot".into()),
            color: Some(vec![0.1, 0.2]),
            tint: Some(0.5),
            overprint: Some(true),
            image_type: Some(vec![1.0, 2.0]),
            transparency: Some(false),
            main_image: None,
            included_image_dimensions: None,
            included_image_quality: None,
        }
    );

    assert_eq!(
        details[1],
        OpiResourceDetail::Form(OpiProxyDetail {
            name: "Fm".into(),
            object: Some(ObjectId::new(5, 0)),
            detail: OpiDetail {
                version: 2.0,
                file: "proxy.pdf".into(),
                id: None,
                comments: None,
                size: None,
                crop: None,
                crop_fixed: None,
                position: None,
                resolution: None,
                color_type: None,
                color: None,
                tint: None,
                overprint: None,
                image_type: None,
                transparency: None,
                main_image: None,
                included_image_dimensions: None,
                included_image_quality: None,
            },
        })
    );
}

#[test]
fn reads_version_two_opi_fields_and_follows_inherited_resources() {
    let doc = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources 4 0 R >>".into(),
        "<< /XObject 5 0 R /ProcSet [/PDF] >>".into(),
        "<< /Im 6 0 R >>".into(),
        image_opi(
            "/OPI << /Version 2 /F << /F (fallback.pdf) >> /MainImage (full.tif) \
             /Size [300 400] /CropRect [1 2 3 4] /Overprint false \
             /IncludedImageDimensions [10 20] /IncludedImageQuality 0.75 >>",
        ),
    ]));
    let details = doc.page_opi_details(0).expect("reads details");
    assert_eq!(
        details,
        vec![OpiResourceDetail::Image(OpiImageDetail {
            name: "Im".into(),
            object: Some(ObjectId::new(6, 0)),
            detail: OpiDetail {
                version: 2.0,
                file: "fallback.pdf".into(),
                id: None,
                comments: None,
                size: Some([300.0, 400.0]),
                crop: Some(Rect::new(1.0, 2.0, 3.0, 4.0)),
                crop_fixed: None,
                position: None,
                resolution: None,
                color_type: None,
                color: None,
                tint: None,
                overprint: Some(false),
                image_type: None,
                transparency: None,
                main_image: Some("full.tif".into()),
                included_image_dimensions: Some([10.0, 20.0]),
                included_image_quality: Some(0.75),
            },
        })]
    );
}

#[test]
fn skips_null_and_absent_opi_entries() {
    let doc = document(
        "/A 4 0 R /B 5 0 R",
        &[image_opi("/OPI null"), image_opi(""), form_opi("/OPI null")],
    );
    assert!(
        doc.page_opi_details(0).expect("reads").is_empty(),
        "null and absent OPI entries are skipped"
    );

    let empty = open(&pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]));
    assert!(empty.page_opi_details(0).expect("absent").is_empty());
    assert!(empty.page_opi_details(1).is_err());
}

#[test]
fn refuses_malformed_opi_entries() {
    let bad = [
        "/OPI << /F (a.pdf) /Size [1 2] >>",
        "/OPI << /Version 3 /F (a.pdf) >>",
        "/OPI << /Version (1.3) /F (a.pdf) >>",
        "/OPI << /Version 1.3 >>",
        "/OPI << /Version 1.3 /F () >>",
        "/OPI << /Version 1.3 /F 42 >>",
        "/OPI << /Version 1.3 /F << /X 1 >> >>",
        "/OPI << /Version 1.3 /F << /UF 42 >> >>",
        "/OPI << /Version 1.3 /F (a.pdf) /Size [1 2 3] >>",
        "/OPI << /Version 1.3 /F (a.pdf) /Size [1 (two)] >>",
        "/OPI << /Version 1.3 /F (a.pdf) /CropRect [0 0 1] >>",
        "/OPI << /Version 1.3 /F (a.pdf) /CropFixed [0 0 1 2 3] >>",
        "/OPI << /Version 1.3 /F (a.pdf) /ID 42 >>",
        "/OPI << /Version 1.3 /F (a.pdf) /Comments 42 >>",
        "/OPI << /Version 1.3 /F (a.pdf) /ColorType 42 >>",
        "/OPI << /Version 1.3 /F (a.pdf) /Tint (x) >>",
        "/OPI << /Version 1.3 /F (a.pdf) /Overprint 1 >>",
        "/OPI << /Version 1.3 /F (a.pdf) /Transparency 1 >>",
        "/OPI << /Version 1.3 /F (a.pdf) /MainImage 42 >>",
        "/OPI << /Version 1.3 /F (a.pdf) /IncludedImageDimensions [1] >>",
        "/OPI << /Version 1.3 /F (a.pdf) /IncludedImageQuality (x) >>",
        "/OPI << /Version 1.3 /F (a.pdf) /Color [1 (x)] >>",
        "/OPI << /Version 1.3 /F (a.pdf) /ImageType [1 (x)] >>",
        "/OPI 42",
    ];
    for extra in bad {
        let doc = document("/Im 4 0 R", &[image_opi(extra)]);
        assert!(
            doc.page_opi_details(0).is_err(),
            "image {extra} must be refused"
        );
        let doc = document("/Fm 4 0 R", &[form_opi(extra)]);
        assert!(
            doc.page_opi_details(0).is_err(),
            "form {extra} must be refused"
        );
    }
}

#[test]
fn refuses_oversized_resource_and_dictionary_caps() {
    let mut resources = String::new();
    for index in 0..=4096 {
        resources.push_str(&format!("/I{index} 4 0 R "));
    }
    let doc = document(&resources, &[image_opi("")]);
    assert!(doc.page_opi_details(0).is_err());

    let mut extra = String::new();
    for index in 0..=4096 {
        extra.push_str(&format!("/K{index} {index} "));
    }
    let doc = document(
        "/Im 4 0 R",
        &[image_opi(&format!(
            "/OPI << /Version 1.3 /F (a.pdf) {extra} >>"
        ))],
    );
    assert!(doc.page_opi_details(0).is_err());

    let mut numbers = String::new();
    for index in 0..=64 {
        numbers.push_str(&format!("{index} "));
    }
    let doc = document(
        "/Im 4 0 R",
        &[image_opi(&format!(
            "/OPI << /Version 1.3 /F (a.pdf) /Color [{numbers}] >>"
        ))],
    );
    assert!(doc.page_opi_details(0).is_err());

    let long = "x".repeat(5000);
    let doc = document(
        "/Im 4 0 R",
        &[image_opi(&format!(
            "/OPI << /Version 1.3 /F (a.pdf) /Comments ({long}) >>"
        ))],
    );
    assert!(doc.page_opi_details(0).is_err());
}

#[test]
fn refuses_malformed_resource_dictionaries() {
    let bad = [
        "/XObject 42",
        "/XObject << / 4 0 R >>",
        "/XObject << /Im 4 0 R >> /XObject 42",
    ];
    for resources in bad {
        let doc = open(&pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                 /Resources << {resources} >> >>"
            ),
            image_opi(""),
        ]));
        assert!(doc.page_opi_details(0).is_err(), "{resources}");
    }
}

#[test]
fn keeps_aliases_and_reports_each_resource_name() {
    let doc = document(
        "/First 4 0 R /Second 4 0 R",
        &[image_opi("/OPI << /Version 1.3 /F (a.pdf) >>")],
    );
    let details = doc.page_opi_details(0).expect("reads details");
    assert_eq!(details.len(), 2);
    for (index, name) in ["First", "Second"].into_iter().enumerate() {
        let OpiResourceDetail::Image(image) = &details[index] else {
            panic!("alias {name} is an image XObject");
        };
        assert_eq!(image.name, name);
        assert_eq!(image.object, Some(ObjectId::new(4, 0)));
        assert_eq!(image.detail.file, "a.pdf");
    }
}
