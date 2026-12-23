//! Library tests for wave 17 authoring: document parts, article threads and
//! optional-content groups and configurations.

use pdf2::{
    ArticleBeadEntry, ArticleThreadEntry, Document, DocumentPartEntry, MutableDocument, ObjectId,
    OptionalContentBaseState, OptionalContentConfiguration, OptionalContentGroupSpec, Rect,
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

fn two_page_pdf() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
    ])
}

fn oc_fixture() -> Vec<u8> {
    build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".into(),
        "<< /Type /OCG /Name (Existing) >>".into(),
        "<< /OCGs [4 0 R] /D << /BaseState /ON /ON [4 0 R] >> /Configs [] >>".into(),
    ])
}

#[test]
fn document_parts_authoring_round_trips_a_tree() {
    let mut edit = MutableDocument::new(Document::open(two_page_pdf()).expect("opens"));
    assert!(edit.base().document_parts().expect("parts").is_empty());
    let tree = vec![DocumentPartEntry {
        children: vec![
            DocumentPartEntry::default(),
            DocumentPartEntry {
                children: vec![DocumentPartEntry::default()],
            },
        ],
    }];
    edit.set_document_parts(&tree).expect("set parts");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let parts = reopened.document_parts().expect("read parts");
    assert_eq!(parts.len(), 5);
    assert_eq!(parts[0].parent, None);
    assert_eq!(parts[0].children.len(), 1);
    let root = parts[0].id.expect("root id");
    assert_eq!(parts[1].parent, Some(root));
    assert_eq!(parts[1].children.len(), 2);
    let middle = parts[1].id.expect("middle id");
    assert_eq!(parts[2].parent, Some(middle));
    assert!(parts[2].children.is_empty());
    assert_eq!(parts[3].parent, Some(middle));
    assert_eq!(parts[3].children.len(), 1);
    assert_eq!(parts[4].parent, parts[3].id);
    assert!(parts[4].children.is_empty());

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear.clear_document_parts().expect("clear parts");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    assert!(reopened.document_parts().expect("parts").is_empty());
}

#[test]
fn article_threads_authoring_round_trips_beads_and_page_links() {
    let mut edit = MutableDocument::new(Document::open(two_page_pdf()).expect("opens"));
    let threads = vec![
        ArticleThreadEntry {
            title: Some("Story".into()),
            author: Some("Writer".into()),
            subject: Some("Subject".into()),
            keywords: Some("a, b".into()),
            beads: vec![
                ArticleBeadEntry {
                    page: 0,
                    rect: Rect::new(10.0, 20.0, 100.0, 120.0),
                },
                ArticleBeadEntry {
                    page: 1,
                    rect: Rect::new(5.0, 6.0, 50.0, 60.0),
                },
            ],
        },
        ArticleThreadEntry {
            beads: vec![ArticleBeadEntry {
                page: 0,
                rect: Rect::new(150.0, 10.0, 250.0, 90.0),
            }],
            ..ArticleThreadEntry::default()
        },
    ];
    edit.set_article_threads(&threads).expect("set threads");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let read = reopened.article_threads().expect("read threads");
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].title.as_deref(), Some("Story"));
    assert_eq!(read[0].author.as_deref(), Some("Writer"));
    assert_eq!(read[0].subject.as_deref(), Some("Subject"));
    assert_eq!(read[0].keywords.as_deref(), Some("a, b"));
    assert_eq!(read[0].beads.len(), 2);
    assert_eq!(read[0].beads[0].page_index, 0);
    assert_eq!(read[0].beads[1].page_index, 1);
    assert_eq!(read[0].beads[1].rect, Rect::new(5.0, 6.0, 50.0, 60.0));
    assert_eq!(read[1].beads.len(), 1);
    assert_eq!(read[1].beads[0].rect, Rect::new(150.0, 10.0, 250.0, 90.0));

    let pages = reopened.pages().expect("pages");
    let page_beads = |index: usize| {
        reopened
            .get_object(pages[index].id.expect("page id"))
            .expect("page")
            .as_dict()
            .and_then(|dict| dict.get(b"B"))
            .and_then(|object| object.as_array())
            .map_or(0, |items| items.len())
    };
    assert_eq!(page_beads(0), 2);
    assert_eq!(page_beads(1), 1);

    let mut clear = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    clear.clear_article_threads().expect("clear threads");
    let saved = clear.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    assert!(reopened.article_threads().expect("threads").is_empty());
    let pages = reopened.pages().expect("pages");
    for page in pages {
        let dict = reopened
            .get_object(page.id.expect("page id"))
            .expect("page");
        let dict = dict.as_dict().expect("page dict");
        assert!(!dict.contains_key(b"B"));
    }
}

#[test]
fn article_threads_refuse_empty_threads_and_bad_pages_atomically() {
    let mut edit = MutableDocument::new(Document::open(two_page_pdf()).expect("opens"));
    let before = edit.save_incremental().expect("baseline");
    let empty = edit.set_article_threads(&[ArticleThreadEntry::default()]);
    assert!(empty.is_err());
    let past = edit.set_article_threads(&[ArticleThreadEntry {
        beads: vec![ArticleBeadEntry {
            page: 2,
            rect: Rect::new(0.0, 0.0, 1.0, 1.0),
        }],
        ..ArticleThreadEntry::default()
    }]);
    assert!(past.is_err());
    let saved = edit.save_incremental().expect("unchanged");
    assert_eq!(before, saved);
}

#[test]
fn optional_content_groups_add_update_and_remove() {
    let mut edit = MutableDocument::new(Document::open(oc_fixture()).expect("opens"));
    let added = edit
        .add_optional_content_group(&OptionalContentGroupSpec {
            name: "Layer A".into(),
            intent: vec!["Design".into()],
            visible_by_default: true,
        })
        .expect("add A");
    let hidden = edit
        .add_optional_content_group(&OptionalContentGroupSpec {
            name: "Layer B".into(),
            intent: vec![],
            visible_by_default: false,
        })
        .expect("add B");
    assert_ne!(added, hidden);
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let content = reopened
        .optional_content()
        .expect("read")
        .expect("properties");
    let names: Vec<Option<&str>> = content
        .groups
        .iter()
        .map(|group| group.name.as_deref())
        .collect();
    assert_eq!(
        names,
        vec![Some("Existing"), Some("Layer A"), Some("Layer B")]
    );
    let layer_a = content
        .groups
        .iter()
        .find(|group| group.name.as_deref() == Some("Layer A"))
        .expect("A");
    assert_eq!(layer_a.intent, vec!["Design".to_string()]);
    assert!(layer_a.visible_by_default);
    let layer_b = content
        .groups
        .iter()
        .find(|group| group.name.as_deref() == Some("Layer B"))
        .expect("B");
    assert_eq!(layer_b.intent, vec!["View".to_string()]);
    assert!(!layer_b.visible_by_default);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.update_optional_content_group(
        added,
        &OptionalContentGroupSpec {
            name: "Layer A2".into(),
            intent: vec!["View".into(), "Design".into()],
            visible_by_default: false,
        },
    )
    .expect("update A");
    edit.remove_optional_content_group(hidden)
        .expect("remove B");
    let saved = edit.save_incremental().expect("save edit");
    let reopened = Document::open(&saved[..]).expect("reopen edit");
    let groups = reopened.optional_content_groups().expect("groups");
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1].name.as_deref(), Some("Layer A2"));
    assert_eq!(
        groups[1].intent,
        vec!["View".to_string(), "Design".to_string()]
    );
    assert!(!groups[1].visible_by_default);
}

#[test]
fn optional_content_group_authoring_refuses_duplicates_and_referenced_removal() {
    let mut edit = MutableDocument::new(Document::open(oc_fixture()).expect("opens"));
    assert!(
        edit.add_optional_content_group(&OptionalContentGroupSpec {
            name: "Existing".into(),
            intent: vec![],
            visible_by_default: true,
        })
        .is_err()
    );
    assert!(
        edit.add_optional_content_group(&OptionalContentGroupSpec {
            name: "".into(),
            intent: vec![],
            visible_by_default: true,
        })
        .is_err()
    );
    assert!(
        edit.update_optional_content_group(
            ObjectId::new(999, 0),
            &OptionalContentGroupSpec {
                name: "Nope".into(),
                intent: vec![],
                visible_by_default: true,
            },
        )
        .is_err()
    );

    let referenced = build_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties 5 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /OC 6 0 R >>".into(),
        "<< /OCGs [6 0 R] /D << /BaseState /ON >> >>".into(),
        "<< /Type /OCG /Name (Used) >>".into(),
    ]);
    let mut edit = MutableDocument::new(Document::open(referenced).expect("opens"));
    assert!(
        edit.remove_optional_content_group(ObjectId::new(6, 0))
            .is_err()
    );
    let saved = edit.save_incremental().expect("unchanged");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert_eq!(reopened.optional_content_groups().expect("groups").len(), 1);
}

#[test]
fn optional_content_configurations_author_and_select() {
    let mut edit = MutableDocument::new(Document::open(oc_fixture()).expect("opens"));
    let existing = ObjectId::new(4, 0);
    let second = edit
        .add_optional_content_group(&OptionalContentGroupSpec {
            name: "Second".into(),
            intent: vec![],
            visible_by_default: true,
        })
        .expect("add second");
    edit.set_optional_content_configurations(
        &[
            OptionalContentConfiguration {
                name: "Light".into(),
                base_state: OptionalContentBaseState::On,
                on: vec![existing],
                off: vec![second],
            },
            OptionalContentConfiguration {
                name: "Dark".into(),
                base_state: OptionalContentBaseState::Off,
                on: vec![second],
                off: vec![existing],
            },
        ],
        Some("Light"),
    )
    .expect("set configs");
    let saved = edit.save_incremental().expect("save");
    let reopened = Document::open(&saved[..]).expect("reopen");
    let configs = reopened
        .optional_content_configurations()
        .expect("read configs");
    assert_eq!(configs.len(), 2);
    assert_eq!(configs[0].name, "Light");
    assert_eq!(configs[0].base_state, OptionalContentBaseState::On);
    assert_eq!(configs[0].on, vec![existing]);
    assert_eq!(configs[0].off, vec![second]);
    assert_eq!(configs[1].name, "Dark");
    assert_eq!(configs[1].base_state, OptionalContentBaseState::Off);
    assert_eq!(
        reopened
            .optional_content_selected_configuration()
            .expect("selected"),
        Some("Light".into())
    );
    let content = reopened
        .optional_content()
        .expect("content")
        .expect("properties");
    let visible: Vec<bool> = content
        .groups
        .iter()
        .map(|group| group.visible_by_default)
        .collect();
    assert_eq!(visible, vec![true, false]);

    let mut edit = MutableDocument::new(Document::open(&saved[..]).expect("reopen"));
    edit.clear_optional_content_configurations()
        .expect("clear configs");
    let saved = edit.save_incremental().expect("save clear");
    let reopened = Document::open(&saved[..]).expect("reopen clear");
    assert!(
        reopened
            .optional_content_configurations()
            .expect("configs")
            .is_empty()
    );
    assert_eq!(
        reopened
            .optional_content_selected_configuration()
            .expect("selected"),
        None
    );
}

#[test]
fn optional_content_configuration_authoring_refuses_invalid_inputs() {
    let mut edit = MutableDocument::new(Document::open(oc_fixture()).expect("opens"));
    let existing = ObjectId::new(4, 0);
    let unknown = ObjectId::new(99, 0);
    let bad = [
        (
            vec![OptionalContentConfiguration {
                name: "".into(),
                base_state: OptionalContentBaseState::On,
                on: vec![],
                off: vec![],
            }],
            None,
        ),
        (
            vec![
                OptionalContentConfiguration {
                    name: "A".into(),
                    base_state: OptionalContentBaseState::On,
                    on: vec![],
                    off: vec![],
                },
                OptionalContentConfiguration {
                    name: "A".into(),
                    base_state: OptionalContentBaseState::On,
                    on: vec![],
                    off: vec![],
                },
            ],
            None,
        ),
        (
            vec![OptionalContentConfiguration {
                name: "A".into(),
                base_state: OptionalContentBaseState::On,
                on: vec![unknown],
                off: vec![],
            }],
            None,
        ),
        (
            vec![OptionalContentConfiguration {
                name: "A".into(),
                base_state: OptionalContentBaseState::On,
                on: vec![existing],
                off: vec![existing],
            }],
            None,
        ),
        (
            vec![OptionalContentConfiguration {
                name: "A".into(),
                base_state: OptionalContentBaseState::On,
                on: vec![],
                off: vec![],
            }],
            Some("Missing"),
        ),
    ];
    for (configs, selected) in bad {
        assert!(
            edit.set_optional_content_configurations(&configs, selected)
                .is_err()
        );
    }
    let saved = edit.save_incremental().expect("unchanged");
    let reopened = Document::open(&saved[..]).expect("reopen");
    assert!(
        reopened
            .optional_content_configurations()
            .expect("configs")
            .is_empty()
    );
}
