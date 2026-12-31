//! Portfolio collection colors `/Collection /Colors` reading and authoring
//! (§12.3.5, Table 157).

use pdf2::{CollectionColors, Document, DocumentBuilder, Error, MutableDocument, Rect};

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

fn with_colors(colors: &str) -> Document {
    with_catalog(&format!(
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Type /Collection /View /T /Colors {colors} >> >>"
    ))
}

fn reopened(edit: MutableDocument) -> Document {
    Document::open(edit.save_incremental().expect("saves")).expect("opens")
}

#[test]
fn reads_every_color_and_treats_absent_entries_as_none() {
    let doc = with_colors(
        "<< /Type /CollectionColors /Background [1 0 0] /CardBackground [0.25 0.5 0.75] \
         /CardBorder [0 0 0] /PrimaryText [0 0 1] /SecondaryText [0.5 0.5 0.5] >>",
    );
    assert_eq!(
        doc.collection_colors().expect("reads"),
        Some(CollectionColors {
            background: Some([1.0, 0.0, 0.0]),
            card_background: Some([0.25, 0.5, 0.75]),
            card_border: Some([0.0, 0.0, 0.0]),
            primary_text: Some([0.0, 0.0, 1.0]),
            secondary_text: Some([0.5, 0.5, 0.5]),
        })
    );

    let partial = with_colors("<< /PrimaryText [0.1 0.2 0.3] >>");
    assert_eq!(
        partial.collection_colors().expect("reads"),
        Some(CollectionColors {
            primary_text: Some([0.1, 0.2, 0.3]),
            ..CollectionColors::default()
        })
    );

    let absent_colors =
        with_catalog("<< /Type /Catalog /Pages 2 0 R /Collection << /View /D >> >>");
    assert_eq!(absent_colors.collection_colors().expect("reads"), None);
    let absent_collection = with_catalog("<< /Type /Catalog /Pages 2 0 R >>");
    assert_eq!(absent_collection.collection_colors().expect("reads"), None);
    let null_colors = with_colors("null");
    assert_eq!(null_colors.collection_colors().expect("reads"), None);
}

fn assert_malformed(result: pdf2::Result<Option<CollectionColors>>, what: &str) {
    let error = result.expect_err("must refuse");
    assert!(
        matches!(error, Error::Malformed { what: actual, .. } if actual == what),
        "expected Malformed {what:?}, got {error:?}"
    );
}

#[test]
fn refuses_bad_colors_dictionary_shapes_and_components() {
    assert_malformed(
        with_colors("[]").collection_colors(),
        "/Collection /Colors must be a dictionary",
    );
    assert_malformed(
        with_colors("<< /Type /Other >>").collection_colors(),
        "/Collection /Colors /Type must be /CollectionColors",
    );
    assert_malformed(
        with_colors("<< /Background 0.5 >>").collection_colors(),
        "a collection /Colors entry must be an array",
    );
    assert_malformed(
        with_colors("<< /Background [0 0] >>").collection_colors(),
        "a collection /Colors color must hold three numbers",
    );
    assert_malformed(
        with_colors("<< /Background [/red 0 0] >>").collection_colors(),
        "a collection /Colors color entry must be a number",
    );
    assert_malformed(
        with_colors("<< /Background [0 0 1.5] >>").collection_colors(),
        "a collection color component must be finite and in 0..=1",
    );
    assert_malformed(
        with_colors("<< /CardBorder [-0.1 0 0] >>").collection_colors(),
        "a collection color component must be finite and in 0..=1",
    );
    assert_malformed(
        with_catalog("<< /Type /Catalog /Pages 2 0 R /Collection [0 0 0] >>").collection_colors(),
        "/Collection must be a dictionary",
    );
}

#[test]
fn authoring_round_trips_preserves_collection_keys_and_clears() {
    let doc = with_catalog(
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Type /Collection /View /T \
         /Sort << /S /Title >> >> >>",
    );
    let mut edit = MutableDocument::new(doc);
    let colors = CollectionColors {
        background: Some([1.0, 0.0, 0.0]),
        card_background: Some([0.0, 1.0, 0.5]),
        card_border: None,
        primary_text: Some([0.0, 0.0, 0.0]),
        secondary_text: None,
    };
    edit.set_collection_colors(&colors).expect("writes");
    let doc = reopened(edit);
    assert_eq!(doc.collection_colors().expect("reads"), Some(colors));
    let collection = doc.collection().expect("reads").expect("present");
    assert_eq!(collection.view.as_deref(), Some("T"));
    assert_eq!(
        collection.sort.as_ref().map(|sort| sort.key.as_str()),
        Some("Title")
    );

    // Replacing colors and clearing keeps the other collection entries.
    let mut edit = MutableDocument::new(doc);
    edit.clear_collection_colors().expect("clears");
    let doc = reopened(edit);
    assert_eq!(doc.collection_colors().expect("reads"), None);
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
        "<< /Type /Catalog /Pages 2 0 R /Collection << /Colors << /Background [0 0 0] >> >> >>",
    );
    let mut edit = MutableDocument::new(doc);
    edit.clear_collection_colors().expect("clears");
    let doc = reopened(edit);
    assert_eq!(doc.collection().expect("reads"), None);
    assert_eq!(doc.collection_colors().expect("reads"), None);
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
    let colors = CollectionColors {
        secondary_text: Some([0.2, 0.4, 0.6]),
        ..CollectionColors::default()
    };
    edit.set_collection_colors(&colors).expect("writes");
    let doc = reopened(edit);
    assert_eq!(doc.collection_colors().expect("reads"), Some(colors));
    let collection = doc.collection().expect("reads").expect("present");
    assert_eq!(collection.view.as_deref(), Some("D"));
    assert_eq!(collection.fields.len(), 1);
}

#[test]
fn invalid_authoring_is_refused_before_any_change() {
    let doc = with_colors("<< /Background [0.1 0.2 0.3] >>");
    let mut edit = MutableDocument::new(doc);
    let before = edit.save_incremental().expect("saves");
    for color in [
        [0.0, 1.5, 0.0],
        [-0.1, 0.0, 0.0],
        [f64::NAN, 0.0, 0.0],
        [0.0, f64::INFINITY, 0.5],
    ] {
        let bad = CollectionColors {
            primary_text: Some(color),
            ..CollectionColors::default()
        };
        assert!(edit.set_collection_colors(&bad).is_err());
    }
    assert_eq!(edit.save_incremental().expect("saves"), before);
}

#[test]
fn builder_authors_and_clears_collection_colors() {
    let mut builder = DocumentBuilder::new();
    builder.add_page(Rect::new(0.0, 0.0, 100.0, 100.0), "");
    builder
        .set_collection(&pdf2::Collection {
            view: Some("H".into()),
            ..pdf2::Collection::default()
        })
        .expect("writes collection");
    let colors = CollectionColors {
        background: Some([0.5, 0.5, 0.5]),
        ..CollectionColors::default()
    };
    builder
        .set_collection_colors(&colors)
        .expect("writes colors");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(doc.collection_colors().expect("reads"), Some(colors));
    assert_eq!(
        doc.collection()
            .expect("reads")
            .expect("present")
            .view
            .as_deref(),
        Some("H")
    );
    builder.clear_collection_colors().expect("clears");
    let doc = Document::open(builder.save().expect("saves")).expect("opens");
    assert_eq!(doc.collection_colors().expect("reads"), None);
}
