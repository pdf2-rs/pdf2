//! Optional content configuration layout read/write tests (§8.11.4.3).

use pdf2::{
    Document, MutableDocument, Object, ObjectId, OcOrderEntry, OptionalContentLayout,
    OptionalContentListMode,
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

fn layout_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (Existing) >>".into(),
        "<< /Type /OCG /Name (Second) >>".into(),
        "<< /Type /OCG /Name (Third) >>".into(),
        "<< /OCGs [4 0 R 5 0 R 6 0 R] /D << /BaseState /OFF /ON [5 0 R] /OFF [6 0 R] >> /Configs [8 0 R] >>".into(),
        "<< /Name (Light) /BaseState /ON /ON [4 0 R] /OFF [5 0 R] /Creator (Test) /Order [4 0 R] >>".into(),
    ])
}

fn with_layout(entry: &str) -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (Existing) >>".into(),
        "<< /Type /OCG /Name (Undeclared) >>".into(),
        "<< /Type /OCG /Name (Third) >>".into(),
        "<< /OCGs [4 0 R 6 0 R] /D << /BaseState /ON >> /Configs [8 0 R] >>".into(),
        format!("<< /Name (Bad) /BaseState /ON {entry} >>"),
    ])
}

fn nested_order(depth: usize, id: ObjectId) -> Vec<OcOrderEntry> {
    let mut entries = vec![OcOrderEntry::Group(id)];
    for _ in 0..depth {
        entries = vec![OcOrderEntry::Array(entries)];
    }
    entries
}

#[test]
fn configuration_layout_round_trips_and_preserves_fields() {
    let before = Document::open(&layout_fixture()[..]).expect("opens");
    let before_content = before.optional_content().expect("content");
    let id4 = ObjectId::new(4, 0);
    let id5 = ObjectId::new(5, 0);
    let id6 = ObjectId::new(6, 0);
    let layout = OptionalContentLayout {
        order: vec![
            OcOrderEntry::Array(vec![
                OcOrderEntry::Group(id4),
                OcOrderEntry::Array(vec![OcOrderEntry::Group(id5)]),
            ]),
            OcOrderEntry::Group(id6),
        ],
        rbgroups: vec![vec![id4, id5]],
        locked: vec![id6, id4],
        list_mode: OptionalContentListMode::VisiblePages,
    };
    let mut edit = MutableDocument::new(Document::open(&layout_fixture()[..]).expect("opens"));
    edit.set_optional_content_configuration_layout("Light", &layout)
        .expect("writes layout");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_configuration_layout("Light")
            .expect("reads layout"),
        layout
    );
    let configs = doc.optional_content_configurations().expect("configs");
    assert_eq!(configs.len(), 1);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].base_state, pdf2::OptionalContentBaseState::On);
    assert_eq!(configs[0].on, vec![id4]);
    assert_eq!(configs[0].off, vec![id5]);
    assert_eq!(doc.optional_content().expect("content"), before_content);
    let Object::Dictionary(config) = doc.get_object(ObjectId::new(8, 0)).expect("object") else {
        panic!("config is a dictionary");
    };
    assert!(config.get(b"Creator").is_some(), "unknown fields preserved");
    assert!(config.get(b"Name").is_some() && config.get(b"BaseState").is_some());
}

#[test]
fn default_configuration_layout_round_trips_and_preserves_configs() {
    let before = Document::open(&layout_fixture()[..]).expect("opens");
    let before_content = before.optional_content().expect("content");
    let id4 = ObjectId::new(4, 0);
    let id5 = ObjectId::new(5, 0);
    let named = OptionalContentLayout {
        order: vec![OcOrderEntry::Group(id5)],
        rbgroups: vec![vec![id4, id5]],
        locked: vec![id4],
        list_mode: OptionalContentListMode::VisiblePages,
    };
    let default = OptionalContentLayout {
        order: vec![
            OcOrderEntry::Array(vec![OcOrderEntry::Group(id4)]),
            OcOrderEntry::Group(id5),
        ],
        rbgroups: vec![vec![id5]],
        locked: vec![id5],
        list_mode: OptionalContentListMode::AllPages,
    };
    let mut edit = MutableDocument::new(Document::open(&layout_fixture()[..]).expect("opens"));
    edit.set_optional_content_configuration_layout("Light", &named)
        .expect("writes named layout");
    edit.set_optional_content_default_layout(&default)
        .expect("writes default layout");
    let saved = edit.save_incremental().expect("saves");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_default_layout().expect("default"),
        default
    );
    assert_eq!(
        doc.optional_content_configuration_layout("Light")
            .expect("named"),
        named
    );
    assert_eq!(doc.optional_content().expect("content"), before_content);
    let Object::Dictionary(properties) = doc.get_object(ObjectId::new(7, 0)).expect("object")
    else {
        panic!("properties is a dictionary");
    };
    assert!(properties.get(b"D").is_some() && properties.get(b"Configs").is_some());
}

#[test]
fn existing_layers_fixture_reads_default_layout() {
    let doc = Document::open(include_bytes!("fixtures/layers.pdf")).expect("opens fixture");
    let layout = doc
        .optional_content_default_layout()
        .expect("reads default layout");
    assert_eq!(
        layout.order,
        vec![
            OcOrderEntry::Group(ObjectId::new(5, 0)),
            OcOrderEntry::Group(ObjectId::new(6, 0)),
        ]
    );
    assert!(layout.rbgroups.is_empty());
    assert!(layout.locked.is_empty());
    assert_eq!(layout.list_mode, OptionalContentListMode::AllPages);
}

#[test]
fn configuration_layout_refuses_invalid_writes_atomically() {
    let id4 = ObjectId::new(4, 0);
    let id5 = ObjectId::new(5, 0);
    let unknown = ObjectId::new(99, 0);
    let valid = OptionalContentLayout {
        order: vec![OcOrderEntry::Group(id4)],
        rbgroups: vec![vec![id4, id5]],
        locked: vec![id5],
        list_mode: OptionalContentListMode::VisiblePages,
    };
    let invalid = [
        OptionalContentLayout {
            order: vec![OcOrderEntry::Group(unknown)],
            ..valid.clone()
        },
        OptionalContentLayout {
            rbgroups: vec![vec![unknown]],
            ..valid.clone()
        },
        OptionalContentLayout {
            locked: vec![unknown],
            ..valid.clone()
        },
        OptionalContentLayout {
            order: vec![
                OcOrderEntry::Group(id4),
                OcOrderEntry::Array(vec![OcOrderEntry::Group(id4)]),
            ],
            ..valid.clone()
        },
        OptionalContentLayout {
            locked: vec![id4, id4],
            ..valid.clone()
        },
        OptionalContentLayout {
            rbgroups: vec![vec![id4], vec![id5, id4]],
            ..valid.clone()
        },
        OptionalContentLayout {
            order: nested_order(64, id4),
            ..valid.clone()
        },
        OptionalContentLayout {
            order: vec![OcOrderEntry::Array(Vec::new()); 4097],
            rbgroups: Vec::new(),
            locked: Vec::new(),
            list_mode: OptionalContentListMode::AllPages,
        },
    ];
    for layout in invalid {
        let mut edit = MutableDocument::new(Document::open(&layout_fixture()[..]).expect("opens"));
        edit.set_optional_content_configuration_layout("Light", &valid)
            .expect("writes valid");
        assert!(
            edit.set_optional_content_configuration_layout("Light", &layout)
                .is_err(),
            "refuses {layout:?}"
        );
        let saved = edit.save_incremental().expect("saves");
        let doc = Document::open(&saved[..]).expect("reopens");
        assert_eq!(
            doc.optional_content_configuration_layout("Light")
                .expect("reads unchanged"),
            valid
        );
    }
    let mut edit = MutableDocument::new(Document::open(&layout_fixture()[..]).expect("opens"));
    assert!(
        edit.set_optional_content_configuration_layout("Missing", &valid)
            .is_err()
    );
    assert!(
        edit.set_optional_content_configuration_layout("", &valid)
            .is_err()
    );
    let saved = edit.save_incremental().expect("unchanged");
    let doc = Document::open(&saved[..]).expect("reopens");
    assert_eq!(
        doc.optional_content_configuration_layout("Light")
            .expect("original layout"),
        OptionalContentLayout {
            order: vec![OcOrderEntry::Group(id4)],
            rbgroups: Vec::new(),
            locked: Vec::new(),
            list_mode: OptionalContentListMode::AllPages,
        }
    );
}

#[test]
fn configuration_layout_refuses_invalid_reads() {
    let list_mode = Document::open(&with_layout("/ListMode /Odd")[..]).expect("opens");
    assert!(
        list_mode
            .optional_content_configuration_layout("Bad")
            .is_err()
    );
    let undeclared = Document::open(&with_layout("/Order [5 0 R]")[..]).expect("opens");
    assert!(
        undeclared
            .optional_content_configuration_layout("Bad")
            .is_err()
    );
    let duplicate_locked =
        Document::open(&with_layout("/Locked [4 0 R 4 0 R]")[..]).expect("opens");
    assert!(
        duplicate_locked
            .optional_content_configuration_layout("Bad")
            .is_err()
    );
    let overlapping =
        Document::open(&with_layout("/RBGroups [[4 0 R] [4 0 R]]")[..]).expect("opens");
    assert!(
        overlapping
            .optional_content_configuration_layout("Bad")
            .is_err()
    );
    let mut deep = String::from("[");
    for _ in 0..70 {
        deep.push('[');
    }
    deep.push_str("4 0 R");
    for _ in 0..71 {
        deep.push(']');
    }
    let deep_doc = Document::open(&with_layout(&format!("/Order {deep}"))[..]).expect("opens");
    assert!(
        deep_doc
            .optional_content_configuration_layout("Bad")
            .is_err()
    );
    let many = format!("/Order [{}]", "4 0 R ".repeat(4097));
    let many_doc = Document::open(&with_layout(&many)[..]).expect("opens");
    assert!(
        many_doc
            .optional_content_configuration_layout("Bad")
            .is_err()
    );
}
