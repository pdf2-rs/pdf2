//! Portfolio collection split dictionary `/Collection /Split` reading and
//! authoring (§12.3.5, Table 158).

use pdf2::{
    CollectionColors, CollectionSplit, Document, DocumentBuilder, Error, MutableDocument, Rect,
};

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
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

fn with_catalog(catalog: &str) -> Document {
    Document::open(pdf(&[
        catalog.to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
    ]))
    .expect("opens")
}

fn with_split(split: &str) -> Document {
    with_catalog(&format!(
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Type /Collection /View /T /Split {split} >> >>"
    ))
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn reads_direction_and_position_and_treats_absent_entries_as_none() {
    let doc = with_split("<< /Type /CollectionSplit /Direction /H /Position 25.5 >>");
    assert_eq!(
        doc.collection_split().expect("reads"),
        Some(CollectionSplit {
            direction: Some("H".into()),
            position: Some(25.5),
        })
    );

    let vertical = with_split("<< /Type /CollectionSplit /Direction /V /Position 100 >>");
    assert_eq!(
        vertical.collection_split().expect("reads"),
        Some(CollectionSplit {
            direction: Some("V".into()),
            position: Some(100.0),
        })
    );

    let none_direction = with_split("<< /Type /CollectionSplit /Direction /N /Position 0 >>");
    assert_eq!(
        none_direction.collection_split().expect("reads"),
        Some(CollectionSplit {
            direction: Some("N".into()),
            position: Some(0.0),
        })
    );

    let partial = with_split("<< /Type /CollectionSplit /Position 50 >>");
    assert_eq!(
        partial.collection_split().expect("reads"),
        Some(CollectionSplit {
            direction: None,
            position: Some(50.0),
        })
    );

    let empty = with_split("<< /Type /CollectionSplit >>");
    assert_eq!(
        empty.collection_split().expect("reads"),
        Some(CollectionSplit::default())
    );

    let absent_split = with_catalog("<< /Type /Catalog /Pages 2 0 R /Collection << /View /D >> >>");
    assert_eq!(absent_split.collection_split().expect("reads"), None);
    let absent_collection = with_catalog("<< /Type /Catalog /Pages 2 0 R >>");
    assert_eq!(absent_collection.collection_split().expect("reads"), None);
    let null_split = with_split("null");
    assert_eq!(null_split.collection_split().expect("reads"), None);
}

fn assert_malformed(result: pdf2::Result<Option<CollectionSplit>>, what: &str) {
    let error = result.expect_err("must refuse");
    assert!(
        matches!(error, Error::Malformed { what: actual, .. } if actual == what),
        "expected Malformed {what:?}, got {error:?}"
    );
}

#[test]
fn refuses_bad_split_dictionary_shapes_directions_and_positions() {
    assert_malformed(
        with_split("[]").collection_split(),
        "/Collection /Split must be a dictionary",
    );
    assert_malformed(
        with_split("<< /Type /Other >>").collection_split(),
        "/Collection /Split /Type must be /CollectionSplit",
    );
    assert_malformed(
        with_split("<< /Direction /X >>").collection_split(),
        "a collection split /Direction must be H, V or N",
    );
    assert_malformed(
        with_split("<< /Direction 5 >>").collection_split(),
        "a collection split /Direction must be a name",
    );
    assert_malformed(
        with_split("<< /Position /mid >>").collection_split(),
        "a collection split /Position must be a number",
    );
    assert_malformed(
        with_split("<< /Position 101 >>").collection_split(),
        "a collection split /Position must be finite and in 0..=100",
    );
    assert_malformed(
        with_split("<< /Position -0.5 >>").collection_split(),
        "a collection split /Position must be finite and in 0..=100",
    );
    assert_malformed(
        with_catalog("<< /Type /Catalog /Pages 2 0 R /Collection [0 0 0] >>").collection_split(),
        "/Collection must be a dictionary",
    );
}

#[test]
fn authoring_round_trips_preserves_collection_keys_and_clears() {
    let doc = with_catalog(
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Type /Collection /View /T \
         /Sort << /S /Title >> /Colors << /Background [1 0 0] >> >> >>",
    );
    let mut edit = MutableDocument::new(doc);
    let split = CollectionSplit {
        direction: Some("H".into()),
        position: Some(40.0),
    };
    edit.set_collection_split(&split).expect("writes");
    let doc = reopened(edit);
    assert_eq!(doc.collection_split().expect("reads"), Some(split));
    let collection = doc.collection().expect("reads").expect("present");
    assert_eq!(collection.view.as_deref(), Some("T"));
    assert_eq!(
        collection.sort.as_ref().map(|sort| sort.key.as_str()),
        Some("Title")
    );
    assert_eq!(
        doc.collection_colors()
            .expect("reads")
            .and_then(|colors| colors.background),
        Some([1.0, 0.0, 0.0])
    );

    // Replacing and clearing keeps the other collection entries.
    let mut edit = MutableDocument::new(doc);
    edit.set_collection_split(&CollectionSplit {
        direction: Some("V".into()),
        position: None,
    })
    .expect("replaces");
    let doc = reopened(edit);
    assert_eq!(
        doc.collection_split().expect("reads"),
        Some(CollectionSplit {
            direction: Some("V".into()),
            position: None,
        })
    );
    let mut edit = MutableDocument::new(doc);
    edit.clear_collection_split().expect("clears");
    let doc = reopened(edit);
    assert_eq!(doc.collection_split().expect("reads"), None);
    assert_eq!(
        doc.collection()
            .expect("reads")
            .expect("present")
            .view
            .as_deref(),
        Some("T")
    );

    // Clearing the only collection entry removes /Collection.
    let doc = with_catalog(
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Split << /Direction /H >> >> >>",
    );
    let mut edit = MutableDocument::new(doc);
    edit.clear_collection_split().expect("clears");
    let doc = reopened(edit);
    assert_eq!(doc.collection().expect("reads"), None);
    assert_eq!(doc.collection_split().expect("reads"), None);
}

#[test]
fn indirect_collection_is_updated_in_place() {
    let doc = Document::open(pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Collection 4 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
        "<< /View /D /Schema << /Name << /Subtype /S >> >> >>".into(),
    ]))
    .expect("opens");
    let mut edit = MutableDocument::new(doc);
    let split = CollectionSplit {
        direction: Some("V".into()),
        position: Some(75.0),
    };
    edit.set_collection_split(&split).expect("writes");
    let doc = reopened(edit);
    assert_eq!(doc.collection_split().expect("reads"), Some(split));
    let collection = doc.collection().expect("reads").expect("present");
    assert_eq!(collection.view.as_deref(), Some("D"));
    assert_eq!(collection.fields.len(), 1);
}

#[test]
fn invalid_authoring_is_refused_before_any_change() {
    let doc = with_split("<< /Direction /H /Position 10 >>");
    let mut edit = MutableDocument::new(doc);
    let before = edit.save_incremental().expect("saves");
    for split in [
        CollectionSplit {
            direction: Some("X".into()),
            position: None,
        },
        CollectionSplit {
            direction: Some("h".into()),
            position: Some(10.0),
        },
        CollectionSplit {
            direction: None,
            position: Some(-0.1),
        },
        CollectionSplit {
            direction: None,
            position: Some(100.1),
        },
        CollectionSplit {
            direction: None,
            position: Some(f64::NAN),
        },
        CollectionSplit {
            direction: Some("N".into()),
            position: Some(f64::INFINITY),
        },
    ] {
        assert!(edit.set_collection_split(&split).is_err());
    }
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn builder_authors_and_clears_collection_split() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_collection(&pdf2::Collection {
            view: Some("H".into()),
            ..pdf2::Collection::default()
        })
        .expect("writes collection");
    builder
        .set_collection_colors(&CollectionColors {
            background: Some([0.5, 0.5, 0.5]),
            ..CollectionColors::default()
        })
        .expect("writes colors");
    let split = CollectionSplit {
        direction: Some("H".into()),
        position: Some(33.5),
    };
    builder.set_collection_split(&split).expect("writes split");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(doc.collection_split().expect("reads"), Some(split));
    assert_eq!(
        doc.collection()
            .expect("reads")
            .expect("present")
            .view
            .as_deref(),
        Some("H")
    );
    builder.clear_collection_split().expect("clears");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(doc.collection_split().expect("reads"), None);
    assert_eq!(
        doc.collection()
            .expect("reads")
            .expect("present")
            .view
            .as_deref(),
        Some("H")
    );
    assert!(doc.collection_colors().expect("reads").is_some());
}
