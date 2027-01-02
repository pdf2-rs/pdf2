//! Library tests for RichMedia annotation reading (§12.5.6.19, Tables 333–345).

use pdf2::{
    Dictionary, Document, Error, Object, ObjectId, Rect, RichMediaActivation,
    RichMediaActivationCondition, RichMediaAnnotation, RichMediaAsset, RichMediaContent,
    RichMediaDeactivation, RichMediaDeactivationCondition, RichMediaSettings,
};

fn build_pdf(objects: &[String]) -> Vec<u8> {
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

fn blank_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn animation_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("RichMediaAnimation"));
    dict.insert("Subtype", Object::name("Linear"));
    dict.insert("PlayCount", Object::Integer(3));
    dict.insert("Speed", Object::Real(1.5));
    dict
}

fn presentation_dict() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("RichMediaPresentation"));
    dict.insert("Style", Object::name("Windowed"));
    dict.insert("Transparent", Object::Boolean(true));
    dict
}

fn fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R 5 0 R 6 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] \
         /RichMediaContent 7 0 R /RichMediaSettings 8 0 R \
         /T (Clip) /Contents (Play) /F 4 /NM (unique) /Custom 7 >>"
            .into(),
        "<< /Type /Annot /Subtype /Text /Rect [120 120 140 140] /T (skip) >>".into(),
        "<< /Type /Annot /Subtype /RichMedia /Rect [150 150 250 220] \
         /RichMediaContent 7 0 R >>"
            .into(),
        "<< /Type /RichMediaContent /Assets 9 0 R /Configurations [10 0 R] \
         /Views [11 0 R] /Keep 3 >>"
            .into(),
        "<< /Type /RichMediaSettings /Activation 12 0 R /Deactivation 13 0 R >>".into(),
        "<< /Names [(video.mp4) 14 0 R (poster.jpg) 15 0 R] >>".into(),
        "<< /Type /RichMediaConfiguration /Subtype /Video /Name (Main) \
         /Instances [16 0 R] >>"
            .into(),
        "<< /Type /3DView /XN (View) >>".into(),
        "<< /Type /RichMediaActivation /Condition /PO /Animation 17 0 R \
         /View 11 0 R /Configuration 10 0 R /Presentation 18 0 R /Scripts [19 0 R] >>"
            .into(),
        "<< /Type /RichMediaDeactivation /Condition /PC >>".into(),
        "<< /Type /Filespec /F (video.mp4) /UF (video.mp4) >>".into(),
        "<< /Type /Filespec /F (poster.jpg) /UF (poster.jpg) >>".into(),
        "<< /Type /RichMediaInstance /Subtype /Video /Asset 14 0 R >>".into(),
        "<< /Type /RichMediaAnimation /Subtype /Linear /PlayCount 3 /Speed 1.5 >>".into(),
        "<< /Type /RichMediaPresentation /Style /Windowed /Transparent true >>".into(),
        "<< /Type /Filespec /F (script.js) /UF (script.js) >>".into(),
    ])
}

#[test]
fn reads_richmedia_annotations_in_annots_order() {
    let doc = Document::open(fixture()).expect("opens");
    let annotations = doc
        .richmedia_annotations(0)
        .expect("rich media annotations");
    assert_eq!(annotations.len(), 2);
    assert_eq!(
        annotations[0],
        RichMediaAnnotation {
            id: Some(ObjectId::new(4, 0)),
            rect: Rect::new(10.0, 20.0, 110.0, 90.0),
            title: Some("Clip".into()),
            contents: Some("Play".into()),
            flags: 4,
            content: ObjectId::new(7, 0),
            settings: Some(ObjectId::new(8, 0)),
        }
    );
    assert_eq!(
        annotations[1],
        RichMediaAnnotation {
            id: Some(ObjectId::new(6, 0)),
            rect: Rect::new(150.0, 150.0, 250.0, 220.0),
            title: None,
            contents: None,
            flags: 0,
            content: ObjectId::new(7, 0),
            settings: None,
        }
    );
}

#[test]
fn reads_richmedia_content_dictionary() {
    let doc = Document::open(fixture()).expect("opens");
    assert_eq!(
        doc.richmedia_content(ObjectId::new(7, 0)).expect("content"),
        RichMediaContent {
            id: ObjectId::new(7, 0),
            assets: vec![
                RichMediaAsset {
                    name: "video.mp4".into(),
                    file: ObjectId::new(14, 0),
                },
                RichMediaAsset {
                    name: "poster.jpg".into(),
                    file: ObjectId::new(15, 0),
                },
            ],
            configurations: vec![ObjectId::new(10, 0)],
            views: vec![ObjectId::new(11, 0)],
        }
    );
}

#[test]
fn reads_richmedia_settings_dictionary() {
    let doc = Document::open(fixture()).expect("opens");
    assert_eq!(
        doc.richmedia_settings(ObjectId::new(8, 0))
            .expect("settings"),
        RichMediaSettings {
            id: ObjectId::new(8, 0),
            activation: Some(RichMediaActivation {
                condition: RichMediaActivationCondition::PageFocused,
                animation: Some(animation_dict()),
                view: Some(ObjectId::new(11, 0)),
                configuration: Some(ObjectId::new(10, 0)),
                presentation: Some(presentation_dict()),
                scripts: vec![ObjectId::new(19, 0)],
            }),
            deactivation: Some(RichMediaDeactivation {
                condition: RichMediaDeactivationCondition::PageLostFocus,
            }),
        }
    );
}

#[test]
fn reads_direct_activation_and_deactivation_dictionaries() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /RichMediaSettings \
         /Activation << /Type /RichMediaActivation /Condition /PV \
         /Animation << /Subtype /Oscillating /PlayCount 2 /Speed 0.5 >> >> \
         /Deactivation << /Condition /PI >> >>"
            .into(),
    ]);
    let doc = Document::open(pdf).expect("opens");
    let settings = doc
        .richmedia_settings(ObjectId::new(4, 0))
        .expect("settings");
    let activation = settings.activation.expect("activation");
    assert_eq!(
        activation.condition,
        RichMediaActivationCondition::PageVisible
    );
    let mut animation = Dictionary::new();
    animation.insert("Subtype", Object::name("Oscillating"));
    animation.insert("PlayCount", Object::Integer(2));
    animation.insert("Speed", Object::Real(0.5));
    assert_eq!(activation.animation, Some(animation));
    assert_eq!(
        settings.deactivation.expect("deactivation").condition,
        RichMediaDeactivationCondition::PageInvisible
    );
}

#[test]
fn absent_content_and_settings_read_as_empty() {
    let doc = Document::open(blank_pdf()).expect("opens");
    assert!(
        doc.richmedia_annotations(0)
            .expect("no annotations")
            .is_empty()
    );
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] \
         /RichMediaContent 5 0 R >>"
            .into(),
        "<< /Type /RichMediaContent >>".into(),
    ]);
    let doc = Document::open(pdf).expect("opens");
    let content = doc
        .richmedia_content(ObjectId::new(5, 0))
        .expect("empty content");
    assert!(content.assets.is_empty());
    assert!(content.configurations.is_empty());
    assert!(content.views.is_empty());
}

#[test]
fn default_conditions_and_null_entries_read_as_defaults() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Annots [4 0 R] >>"
            .into(),
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] \
         /RichMediaContent 5 0 R /RichMediaSettings 6 0 R /T null /Contents null /F null >>"
            .into(),
        "<< /Type /RichMediaContent /Assets null /Configurations null /Views null >>".into(),
        "<< /Type /RichMediaSettings /Activation 7 0 R /Deactivation 8 0 R >>".into(),
        "<< /Type /RichMediaActivation /Condition null /Animation null \
         /View null /Configuration null /Presentation null /Scripts null >>"
            .into(),
        "<< /Type /RichMediaDeactivation /Condition null >>".into(),
    ]);
    let doc = Document::open(pdf).expect("opens");
    let annotations = doc.richmedia_annotations(0).expect("annotations");
    assert_eq!(annotations[0].title, None);
    assert_eq!(annotations[0].contents, None);
    assert_eq!(annotations[0].flags, 0);
    let settings = doc
        .richmedia_settings(ObjectId::new(6, 0))
        .expect("settings");
    assert_eq!(
        settings.activation.expect("activation").condition,
        RichMediaActivationCondition::Explicit
    );
    assert_eq!(
        settings.deactivation.expect("deactivation").condition,
        RichMediaDeactivationCondition::Explicit
    );
}

#[test]
fn malformed_richmedia_entries_are_rejected() {
    let cases = [
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] >>",
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] /RichMediaContent 5 >>",
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] /RichMediaContent 5 0 R >>",
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] /RichMediaContent 6 0 R /RichMediaSettings 5 >>",
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] /RichMediaContent 6 0 R /T 7 >>",
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] /RichMediaContent 6 0 R /Contents 7 >>",
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] /RichMediaContent 6 0 R /F 1.5 >>",
        "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] /RichMediaContent 6 0 R /RichMediaSettings 7 0 R >>",
    ];
    for case in cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Annots [4 0 R] >>"
                .into(),
            case.into(),
            "42".into(),
            "<< /Type /RichMediaContent >>".into(),
            "43".into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.richmedia_annotations(0).is_err(),
            "annotation {case} must be refused"
        );
    }
}

#[test]
fn reads_richmedia_assets_name_tree_with_kids() {
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /RichMediaContent /Assets 5 0 R >>".into(),
        "<< /Kids [6 0 R] /Names [(root.pdf) 8 0 R] >>".into(),
        "<< /Names [(child.pdf) 9 0 R] >>".into(),
        "<< /Type /Filespec /F (root.pdf) >>".into(),
        "<< /Type /Filespec /F (child.pdf) >>".into(),
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert_eq!(
        doc.richmedia_content(ObjectId::new(4, 0))
            .expect("content")
            .assets,
        vec![
            RichMediaAsset {
                name: "root.pdf".into(),
                file: ObjectId::new(8, 0),
            },
            RichMediaAsset {
                name: "child.pdf".into(),
                file: ObjectId::new(9, 0),
            },
        ]
    );
}

#[test]
fn malformed_richmedia_content_and_settings_are_rejected() {
    let content_cases = [
        "<< /Type /RichMediaContent /Assets 5 >>",
        "<< /Type /RichMediaContent /Assets << /Names 5 >> >>",
        "<< /Type /RichMediaContent /Assets << /Names [(a) 5 0 R (b)] >> >>",
        "<< /Type /RichMediaContent /Assets << /Names [5 0 R 6 0 R] >> >>",
        "<< /Type /RichMediaContent /Assets << /Names [(a) 5] >> >>",
        "<< /Type /RichMediaContent /Assets << /Kids 5 >> >>",
        "<< /Type /RichMediaContent /Configurations 5 >>",
        "<< /Type /RichMediaContent /Configurations [5] >>",
        "<< /Type /RichMediaContent /Views 5 >>",
        "<< /Type /RichMediaContent /Views [5] >>",
    ];
    for case in content_cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
            case.into(),
            "<< /Type /Filespec /F (a) >>".into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.richmedia_content(ObjectId::new(4, 0)).is_err(),
            "content {case} must be refused"
        );
    }
    let settings_cases = [
        "<< /Type /RichMediaSettings /Activation 5 >>",
        "<< /Type /RichMediaSettings /Activation 5 0 R >>",
        "<< /Type /RichMediaSettings /Deactivation 5 >>",
        "<< /Type /RichMediaSettings /Deactivation 5 0 R >>",
        "<< /Type /RichMediaSettings /Activation 6 0 R /Deactivation 7 0 R >>",
    ];
    for case in settings_cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
            case.into(),
            "<< /Type /RichMediaActivation /Condition /XX >>".into(),
            "<< /Type /RichMediaDeactivation /Condition /XX >>".into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.richmedia_settings(ObjectId::new(4, 0)).is_err(),
            "settings {case} must be refused"
        );
    }
}

#[test]
fn malformed_activation_and_deactivation_are_rejected() {
    let activation_cases = [
        "<< /Type /RichMediaActivation /Condition 5 >>",
        "<< /Type /RichMediaActivation /Condition /XX >>",
        "<< /Type /RichMediaActivation /Animation 5 >>",
        "<< /Type /RichMediaActivation /View 5 >>",
        "<< /Type /RichMediaActivation /Configuration 5 >>",
        "<< /Type /RichMediaActivation /Presentation 5 >>",
        "<< /Type /RichMediaActivation /Scripts 5 >>",
        "<< /Type /RichMediaActivation /Scripts [5] >>",
    ];
    for case in activation_cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
            "<< /Type /RichMediaSettings /Activation 5 0 R >>".into(),
            case.into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.richmedia_settings(ObjectId::new(4, 0)).is_err(),
            "activation {case} must be refused"
        );
    }
    let deactivation_cases = [
        "<< /Type /RichMediaDeactivation /Condition 5 >>",
        "<< /Type /RichMediaDeactivation /Condition /XX >>",
    ];
    for case in deactivation_cases {
        let pdf = build_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
            "<< /Type /RichMediaSettings /Deactivation 5 0 R >>".into(),
            case.into(),
        ]);
        let doc = Document::open(pdf).expect("opens");
        assert!(
            doc.richmedia_settings(ObjectId::new(4, 0)).is_err(),
            "deactivation {case} must be refused"
        );
    }
}

#[test]
fn richmedia_dictionary_caps_are_enforced() {
    let long = "a".repeat(4097);
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        format!(
            "<< /Type /Annot /Subtype /RichMedia /Rect [10 20 110 90] \
             /RichMediaContent 5 0 R /T ({long}) >>"
        ),
        "<< /Type /RichMediaContent >>".into(),
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert!(matches!(
        doc.richmedia_annotations(0),
        Err(Error::TooMany { .. })
    ));

    let mut entries = String::new();
    for index in 0..4097 {
        entries.push_str(&format!("/K{index} {index} "));
    }
    let pdf = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        format!("<< /Type /RichMediaContent {entries} >>"),
    ]);
    let doc = Document::open(pdf).expect("opens");
    assert!(matches!(
        doc.richmedia_content(ObjectId::new(4, 0)),
        Err(Error::TooMany { .. })
    ));
}
