//! New-document annotation authoring on [`DocumentBuilder`]: `/Link` actions
//! and markup/shape annotations with generated appearances (§12.4, §12.5).
//!
//! Dictionaries and appearances come from the same shared builders the
//! editing API uses, so a freshly built annotation matches one authored
//! incrementally into an opened document.

use alloc::vec::Vec;

use crate::DestinationView;
use crate::document_edit::annotation_build::{
    self, BuiltAnnotation, MAX_PAGE_ANNOTATIONS, MarkupKind, form_stream,
};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;
use crate::writer::DocumentBuilder;

fn page_annotations(builder: &DocumentBuilder, index: usize) -> Result<Vec<Object>> {
    let id = builder
        .page_object_ids()?
        .get(index)
        .copied()
        .ok_or_else(|| Error::malformed("page index is past the last page"))?;
    let Some(Object::Dictionary(page)) = builder.objects.get(&id.number) else {
        return Err(Error::malformed("the page object is not a dictionary"));
    };
    match page.get(b"Annots") {
        None | Some(Object::Null) => Ok(Vec::new()),
        Some(Object::Array(items)) => Ok(items.clone()),
        Some(_) => Err(Error::malformed("/Annots must be an array")),
    }
}

impl DocumentBuilder {
    fn add_built_annotation(&mut self, index: usize, built: BuiltAnnotation) -> Result<ObjectId> {
        let mut items = page_annotations(self, index)?;
        if items.len() >= MAX_PAGE_ANNOTATIONS {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: MAX_PAGE_ANNOTATIONS,
            });
        }
        let mut annot = built.dict;
        let stream = match built.appearance {
            Some(appearance) => Some(form_stream(
                appearance.width,
                appearance.height,
                appearance.content,
                appearance.resources,
            )?),
            None => None,
        };
        if let Some(stream) = stream {
            let stream_number = self.add_object(Object::Stream(stream));
            let mut ap = Dictionary::new();
            ap.insert("N", Object::reference(ObjectId::new(stream_number, 0)));
            annot.insert("AP", Object::Dictionary(ap));
        }
        let annot_number = self.add_object(Object::Dictionary(annot));
        let annot_id = ObjectId::new(annot_number, 0);
        items.push(Object::reference(annot_id));
        self.page_dictionary_mut(index)?
            .insert("Annots", Object::Array(items));
        Ok(annot_id)
    }

    fn add_link_annotation_to(
        &mut self,
        index: usize,
        rect: Rect,
        target_page: usize,
        view: &DestinationView,
    ) -> Result<ObjectId> {
        let target = self
            .page_object_ids()?
            .get(target_page)
            .copied()
            .ok_or_else(|| Error::malformed("target page index is past the last page"))?;
        let built = annotation_build::page_link_annotation(rect, target, view)?;
        self.add_built_annotation(index, built)
    }

    /// Add a `/Link` annotation over `rect` with a `/URI` action.
    ///
    /// `rect` must have finite coordinates and finite extents and `uri` must
    /// fit the reader's text limit; invalid input or an out-of-range page
    /// index is refused before the builder changes.
    pub fn add_uri_link_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        uri: &str,
    ) -> Result<ObjectId> {
        let built = annotation_build::uri_link_annotation(rect, uri)?;
        self.add_built_annotation(index, built)
    }

    /// Add a `/Link` annotation over `rect` jumping to `target_page`.
    ///
    /// `target_page` is a zero-based index among the pages added so far and
    /// the destination names that page's generated object; an out-of-range
    /// page index or invalid rectangle is refused before the builder changes.
    pub fn add_link_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        target_page: usize,
    ) -> Result<ObjectId> {
        self.add_link_annotation_to(index, rect, target_page, &DestinationView::Fit)
    }

    /// Add a `/Link` annotation over `rect` jumping to `target_page` with
    /// an explicit view.
    ///
    /// The destination writes the target page reference followed by the view
    /// from `view` (`/Fit`, `/FitH`, `/FitV`, `/FitR` or `/XYZ`); its finite
    /// coordinates are checked before the builder changes.
    pub fn add_link_annotation_with_view(
        &mut self,
        index: usize,
        rect: Rect,
        target_page: usize,
        view: &DestinationView,
    ) -> Result<ObjectId> {
        self.add_link_annotation_to(index, rect, target_page, view)
    }

    /// Add a `/Highlight` markup annotation over `rect`.
    ///
    /// The generated `/AP /N` appearance fills the rectangle in `color` at
    /// 35 % opacity; `/QuadPoints` covers the same rectangle and `contents`
    /// (when present) becomes `/Contents`. Invalid colours, garbage
    /// rectangles, page indices and over-long text are refused before the
    /// builder changes.
    pub fn add_highlight_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let built = annotation_build::markup_annotation(
            rect,
            color,
            contents,
            "Highlight",
            MarkupKind::Highlight,
        )?;
        self.add_built_annotation(index, built)
    }

    /// Add an `/Underline` markup annotation under `rect`.
    ///
    /// Validation and the generated appearance match
    /// [`DocumentBuilder::add_highlight_annotation`], drawing a line along
    /// the bottom of the rectangle.
    pub fn add_underline_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let built = annotation_build::markup_annotation(
            rect,
            color,
            contents,
            "Underline",
            MarkupKind::Underline,
        )?;
        self.add_built_annotation(index, built)
    }

    /// Add a `/StrikeOut` markup annotation across `rect`.
    ///
    /// Validation and the generated appearance match
    /// [`DocumentBuilder::add_highlight_annotation`], drawing a line through
    /// the middle of the rectangle.
    pub fn add_strikeout_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let built = annotation_build::markup_annotation(
            rect,
            color,
            contents,
            "StrikeOut",
            MarkupKind::StrikeOut,
        )?;
        self.add_built_annotation(index, built)
    }

    /// Add a `/Squiggly` markup annotation under `rect` with a wavy
    /// appearance.
    ///
    /// Validation and the generated appearance match
    /// [`DocumentBuilder::add_highlight_annotation`].
    pub fn add_squiggly_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let built = annotation_build::markup_annotation(
            rect,
            color,
            contents,
            "Squiggly",
            MarkupKind::Squiggly,
        )?;
        self.add_built_annotation(index, built)
    }

    fn add_shape_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        stroke: [f64; 3],
        fill: Option<[f64; 3]>,
        width: f64,
        ellipse: bool,
    ) -> Result<ObjectId> {
        let built = annotation_build::shape_annotation(rect, stroke, fill, width, ellipse)?;
        self.add_built_annotation(index, built)
    }

    /// Add a `/Square` annotation with an optional interior fill.
    ///
    /// `stroke` and `fill` components must be finite and in `0..=1`, `width`
    /// must be finite and positive, and `rect` must have finite coordinates
    /// and positive extents; a generated `/AP /N` appearance draws the shape.
    /// Invalid input or an out-of-range page index is refused before the
    /// builder changes.
    pub fn add_square_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        stroke: [f64; 3],
        fill: Option<[f64; 3]>,
        width: f64,
    ) -> Result<ObjectId> {
        self.add_shape_annotation(index, rect, stroke, fill, width, false)
    }

    /// Add a `/Circle` (ellipse) annotation with an optional interior fill.
    ///
    /// Validation and the generated appearance match
    /// [`DocumentBuilder::add_square_annotation`].
    pub fn add_circle_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        stroke: [f64; 3],
        fill: Option<[f64; 3]>,
        width: f64,
    ) -> Result<ObjectId> {
        self.add_shape_annotation(index, rect, stroke, fill, width, true)
    }
}
