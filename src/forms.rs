//! Interactive forms (12.7): the field tree, read.
//! A form is an `/AcroForm` dictionary on the catalog whose `/Fields` array
//! holds field dictionaries. A field may be a node — carrying `/Kids` and
//! `/T` but no value of its own — or a leaf with a `/FT` type. The name a
//! caller fills a field by is the fully-qualified one: every ancestor's `/T`
//! concatenated with `.`. The attributes `FT`, `Ff`, `V`, `DV`, `DA` and `Q`
//! are inheritable (12.7.3), so a leaf that says nothing about them takes the
//! nearest ancestor's value; a plan that reads `/FT` only from the leaf fails
//! every file that puts it on the parent, which is most of them.
//! A widget is a field annotation with `/Subtype /Widget` and a `/Rect`.
//! The write side lives in [`crate::edit`]: [`crate::MutableDocument::set_text`]
//! and [`crate::MutableDocument::set_button`] fill a field by name through
//! the tree read here.
//!
//! ```
//! # fn main() -> pdf2::Result<()> {
//! let bytes = std::fs::read("tests/fixtures/forms-fill.pdf")?;
//! let document = pdf2::Document::open(bytes)?;
//! let fields = pdf2::fields(&document)?;
//! let names: Vec<&str> = fields
//!     .iter()
//!     .map(|field| field.name.as_str())
//!     .collect();
//! assert!(names.contains(&"Name.First"), "{names:?}");
//! assert!(names.contains(&"Agree"), "{names:?}");
//! # Ok(())
//! # }
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// How deep `/Kids` may nest before the field tree is refused. Real forms are
/// a handful of levels; a crafted cycle (`/Kids [self]`) must not recurse the
/// stack.
pub(crate) const MAX_FORM_DEPTH: usize = 64;
/// How many fields one `/AcroForm` may produce before the walk is refused. A
/// shared subtree repeated through several parents can otherwise multiply
/// without bound even with the object limit intact.
pub(crate) const MAX_FORM_FIELDS: usize = 65_536;
/// What a field is, from its `/FT` entry (12.7.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// `/Tx`: text.
    Text,
    /// `/Btn`: a button — a checkbox, a radio group or a push button.
    Button,
    /// `/Ch`: a choice — a list box or a combo box.
    Choice,
    /// `/Sig`: a signature.
    Signature,
}

impl FieldKind {
    /// The kind a `/FT` name stands for; `None` for an unknown or missing
    /// type, which is a malformed field rather than a guess.
    pub fn from_name(name: &[u8]) -> Option<Self> {
        match name {
            b"Tx" => Some(Self::Text),
            b"Btn" => Some(Self::Button),
            b"Ch" => Some(Self::Choice),
            b"Sig" => Some(Self::Signature),
            _ => None,
        }
    }

    /// The `/FT` name this kind is written as.
    pub fn as_name(&self) -> &'static str {
        match self {
            Self::Text => "Tx",
            Self::Button => "Btn",
            Self::Choice => "Ch",
            Self::Signature => "Sig",
        }
    }
}
/// A field's value as read: a text value or a state name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    /// A string value, decoded through the string rule (7.9.2).
    Text(String),
    /// A name value — the state a button or choice field selects.
    Name(String),
}

impl FieldValue {
    /// The value as text, for the kinds that carry text.
    ///
    /// For a multi-select choice field's `/V` array this is its first selected
    /// text, or `""` when the selection is empty; use
    /// [`Field::choice_values`] to read every selection.
    pub fn as_text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Name(name) => name,
        }
    }
}
/// One choice option from a field's `/Opt` array (12.7.4.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceOption {
    /// The export value written to `/V` when the option is selected.
    pub export: String,
    /// The display text shown to the user.
    pub display: String,
}

/// A form field with its inherited attributes applied (12.7.3).
#[derive(Debug, Clone)]
pub struct Field {
    /// The fully-qualified name: ancestor `/T`s joined with `.`, then this
    /// field's own `/T`.
    pub name: String,
    /// The field type, inherited when the field itself does not carry `/FT`.
    pub kind: FieldKind,
    /// The current value (`/V`), or `None` when the field has none.
    pub value: Option<FieldValue>,
    /// The default value (`/DV`), with the same shape as [`Field::value`].
    pub default: Option<FieldValue>,
    /// The field's flags (`/Ff`), inherited, defaulting to 0.
    pub flags: i64,
    /// The default appearance string (`/DA`), inherited.
    pub default_appearance: Option<String>,
    /// The quadding (`/Q`): 0 left, 1 centred, 2 right; inherited, default
    /// left.
    pub quadding: i64,
    /// The object ids of the field's own dictionary and of each ancestor it
    /// inherited from, nearest first: the id a fill writes `/V` into is the
    /// first entry.
    pub ids: Vec<ObjectId>,
    /// The widget annotations of this field, in document order.
    pub widgets: Vec<Widget>,
}

/// Read an inheritable entry from the field or its nearest ancestor that states
/// one (12.7.3). A null value is absent and falls through to the ancestor.
pub(crate) fn inherited_entry(
    source: &dyn ObjectSource,
    ids: &[ObjectId],
    key: &[u8],
) -> Result<Option<Object>> {
    for id in ids {
        let object = source.get_object(*id)?;
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let Some(value) = dict.get(key) else {
            continue;
        };
        let mut current = value.clone();
        for _ in 0..32 {
            match current {
                Object::Reference(next) => current = source.get_object(next)?,
                other => {
                    current = other;
                    break;
                }
            }
        }
        if matches!(current, Object::Reference(_)) {
            return Err(Error::malformed("an indirect reference chain is too deep"));
        }
        if matches!(current, Object::Null) {
            continue;
        }
        return Ok(Some(current));
    }
    Ok(None)
}

impl Field {
    /// The `/Opt` choices of a choice field, in declaration order.
    ///
    /// A string entry exports and displays the same text; a two-string array
    /// entry exports the first string and displays the second (when only one
    /// is present it is used for both). A non-choice field or a field without
    /// `/Opt` returns an empty list; a malformed `/Opt` returns an error.
    pub fn choices(&self, document: &Document) -> Result<Vec<ChoiceOption>> {
        if self.kind != FieldKind::Choice {
            return Ok(Vec::new());
        }
        let Some(opt) = inherited_entry(document, &self.ids, b"Opt")? else {
            return Ok(Vec::new());
        };
        let items: &[Object] = match &opt {
            Object::Array(items) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "/Opt entries",
                        limit: 4096,
                    });
                }
                items.as_slice()
            }
            _ => return Err(Error::malformed("/Opt must be an array")),
        };
        let mut options = Vec::with_capacity(items.len());
        for item in items {
            if let Object::Array(parts) = item
                && parts.len() > 4096
            {
                return Err(Error::TooMany {
                    what: "/Opt choice option entries",
                    limit: 4096,
                });
            }
            let resolved;
            let item = match item {
                Object::Array(_) => item,
                _ => {
                    resolved = document
                        .resolve_shallow(Some(item))?
                        .unwrap_or(Object::Null);
                    &resolved
                }
            };
            match item {
                Object::String(string) => {
                    let text = string.text_value();
                    crate::caps::check_text(&text)?;
                    options.push(ChoiceOption {
                        export: text.clone(),
                        display: text,
                    });
                }
                Object::Array(parts) => {
                    if parts.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "/Opt choice option entries",
                            limit: 4096,
                        });
                    }
                    let mut strings = parts.iter().filter_map(|part| {
                        let string = match part {
                            Object::String(string) => Some(string.clone()),
                            _ => document
                                .resolve_shallow(Some(part))
                                .ok()
                                .flatten()
                                .and_then(|part| match part {
                                    Object::String(string) => Some(string),
                                    _ => None,
                                }),
                        }?;
                        Some(string.text_value())
                    });
                    match (strings.next(), strings.next()) {
                        (Some(export), Some(display)) => {
                            crate::caps::check_text(&export)?;
                            crate::caps::check_text(&display)?;
                            options.push(ChoiceOption { export, display })
                        }
                        (Some(text), None) => {
                            crate::caps::check_text(&text)?;
                            options.push(ChoiceOption {
                                export: text.clone(),
                                display: text,
                            });
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        Ok(options)
    }

    /// Whether `/Ff` bit 1 marks the field read-only.
    pub fn is_read_only(&self) -> bool {
        self.flags & 1 != 0
    }

    /// Whether `/Ff` bit 2 marks the field as required.
    pub fn is_required(&self) -> bool {
        self.flags & 2 != 0
    }

    /// Whether `/Ff` bit 3 forbids exporting the field's value.
    pub fn is_no_export(&self) -> bool {
        self.flags & 4 != 0
    }

    /// Whether `/Ff` bit 13 asks for a multi-line text field.
    pub fn is_multiline(&self) -> bool {
        self.flags & (1 << 12) != 0
    }

    /// Whether `/Ff` bit 14 marks a password text field.
    pub fn is_password(&self) -> bool {
        self.flags & (1 << 13) != 0
    }

    /// Whether `/Ff` bit 25 marks a comb text field.
    pub fn is_comb(&self) -> bool {
        self.flags & (1 << 24) != 0
    }

    /// Whether `/Ff` bit 19 allows editing a choice field's value.
    pub fn is_editable(&self) -> bool {
        self.kind == FieldKind::Choice && self.flags & (1 << 18) != 0
    }

    /// Whether `/Ff` bit 18 marks a choice field as a combo box rather than a
    /// list box.
    pub fn is_combo(&self) -> bool {
        self.kind == FieldKind::Choice && self.flags & (1 << 17) != 0
    }

    /// Whether `/Ff` bit 22 allows selecting more than one choice.
    pub fn is_multi_select(&self) -> bool {
        self.kind == FieldKind::Choice && self.flags & (1 << 21) != 0
    }

    /// The zero-based `/I` selection indices of a choice field, in the order
    /// written. A field without `/I` or a non-choice field returns an empty
    /// list; a malformed `/I` returns an error.
    pub fn selected_indices(&self, document: &Document) -> Result<Vec<i64>> {
        if self.kind != FieldKind::Choice {
            return Ok(Vec::new());
        }
        let Some(id) = self.write_id() else {
            return Ok(Vec::new());
        };
        let object = document.get_object(id)?;
        let Some(dict) = object.as_dict() else {
            return Ok(Vec::new());
        };
        let Some(value) = dict.get(b"I") else {
            return Ok(Vec::new());
        };
        crate::forms_lookup::check_array_entries(value, 4096, "/I entries")?;
        let Some(resolved) = document.resolve_shallow(Some(value))? else {
            return Ok(Vec::new());
        };
        let Object::Array(items) = resolved else {
            return Err(Error::malformed("/I must be an array"));
        };
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/I entries",
                limit: 4096,
            });
        }
        let mut indices = Vec::with_capacity(items.len());
        for item in items {
            match document.resolve_shallow(Some(&item))? {
                Some(Object::Integer(index)) => indices.push(index),
                _ => return Err(Error::malformed("/I holds an entry that is not an integer")),
            }
        }
        Ok(indices)
    }

    /// The `/MaxLen` limit of a text field, from the field, its ancestors
    /// (`/MaxLen` is inheritable, Table 229), or its first widget.
    pub fn max_length(&self, document: &Document) -> Result<Option<i64>> {
        for id in &self.ids {
            let object = document.get_object(*id)?;
            let Some(dict) = object.as_dict() else {
                continue;
            };
            if let Some(value) = dict.get(b"MaxLen")
                && let Some(Object::Integer(value)) = document.resolve_shallow(Some(value))?
            {
                return Ok(Some(value));
            }
        }
        if let Some(widget) = self.widgets.first()
            && let Some(value) = widget.dict.get(b"MaxLen")
            && let Some(Object::Integer(value)) = document.resolve_shallow(Some(value))?
        {
            return Ok(Some(value));
        }
        Ok(None)
    }
    /// The object id to write the field's value into: its own dictionary, or
    /// the nearest ancestor's when the field carries none of its own.
    pub fn write_id(&self) -> Option<ObjectId> {
        self.ids.first().copied()
    }

    /// The field's dictionary as read, for the write side to copy and change.
    pub fn dict(&self, document: &Document) -> Result<Dictionary> {
        let id = self
            .write_id()
            .ok_or_else(|| Error::malformed("the field has no object to write into"))?;
        match document.get_object(id)? {
            Object::Dictionary(dict) => Ok(dict),
            _ => Err(Error::malformed("the field's object is not a dictionary")),
        }
    }
}

/// One widget annotation of a field: its dictionary and where it lives.
#[derive(Debug, Clone)]
pub struct Widget {
    /// The annotation dictionary, with `/Subtype /Widget` and a `/Rect`.
    pub dict: Dictionary,
    /// The annotation's object id, `None` when it sits inline in its parent.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
}

/// Every field of the document's `/AcroForm`, in document order, with the
/// inheritance applied and the fully-qualified names built.
///
/// A document without an `/AcroForm` has no form: the answer is empty, not
/// an error.
pub fn fields(document: &Document) -> Result<Vec<Field>> {
    let Some(acro) = acro_form(document)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let inherited = Inherited::default();
    let Some(fields_value) = acro.get(b"Fields") else {
        return Ok(out);
    };
    let owned;
    let items: &[Object] = match fields_value {
        Object::Array(items) => {
            if items.len() > 4096 {
                return Err(Error::TooMany {
                    what: "/AcroForm /Fields entries",
                    limit: 4096,
                });
            }
            items.as_slice()
        }
        Object::Reference(id) => match document.get_object(*id)? {
            Object::Array(items) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "/AcroForm /Fields entries",
                        limit: 4096,
                    });
                }
                owned = items;
                owned.as_slice()
            }
            Object::Null => return Ok(out),
            _ => return Err(Error::malformed("/AcroForm /Fields is not an array")),
        },
        Object::Null => return Ok(out),
        _ => return Err(Error::malformed("/AcroForm /Fields is not an array")),
    };
    out.reserve(items.len());
    for field in items {
        let field_dict = match document.resolve_shallow(Some(field))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(_) => {
                return Err(Error::malformed(
                    "an /AcroForm /Fields entry is not a dictionary",
                ));
            }
            None => return Err(Error::malformed("an /AcroForm /Fields entry is null")),
        };
        let mut field_ids = Vec::new();
        if let Some(id) = field.as_reference() {
            field_ids.push(id);
        }
        collect_fields(
            document,
            &field_dict,
            String::new(),
            &inherited,
            &field_ids,
            0,
            &mut out,
        )?;
    }
    Ok(out)
}

/// The field with the fully-qualified `name`, or `None` when the document
/// has no such field.
pub fn field(document: &Document, name: &str) -> Result<Option<Field>> {
    crate::forms_lookup::field(document, name)
}

/// The `/AcroForm` dictionary of the catalog, resolved, or `None`.
pub(crate) fn acro_form(document: &Document) -> Result<Option<Dictionary>> {
    let catalog = document.catalog()?;
    match catalog.as_dict().and_then(|dict| dict.get(b"AcroForm")) {
        Some(value) => {
            if let Object::Dictionary(dict) = value
                && dict.entries().len() > 4096
            {
                return Err(Error::TooMany {
                    what: "/AcroForm entries",
                    limit: 4096,
                });
            }
            match document.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(dict)) => {
                    if dict.entries().len() > 4096 {
                        return Err(Error::TooMany {
                            what: "/AcroForm entries",
                            limit: 4096,
                        });
                    }
                    Ok(Some(dict))
                }
                Some(Object::Null) | None => Ok(None),
                Some(_) => Err(Error::malformed("/AcroForm is not a dictionary")),
            }
        }
        None => Ok(None),
    }
}

/// The attributes a field inherits from its ancestors (12.7.3).
#[derive(Debug, Clone, Default)]
pub(crate) struct Inherited {
    pub(crate) kind: Option<FieldKind>,
    pub(crate) flags: Option<i64>,
    pub(crate) value: Option<FieldValue>,
    pub(crate) default: Option<FieldValue>,
    pub(crate) default_appearance: Option<String>,
    pub(crate) quadding: Option<i64>,
}

/// Walk one level of the field tree: read the node's own dictionary, update
/// the inherited attributes, and recurse into `/Kids` or record the leaf.
///
/// `ids` carries the ancestor object ids, nearest first; the node's own id,
/// when its dictionary sits in an indirect object, is prepended for the
/// recursion and for the leaf it records.
fn collect_fields(
    document: &Document,
    dict: &Dictionary,
    prefix: String,
    inherited: &Inherited,
    ids: &[ObjectId],
    depth: usize,
    out: &mut Vec<Field>,
) -> Result<()> {
    if depth >= MAX_FORM_DEPTH {
        return Err(Error::TooMany {
            what: "form field depth",
            limit: MAX_FORM_DEPTH,
        });
    }
    if out.len() >= MAX_FORM_FIELDS {
        return Err(Error::TooMany {
            what: "form fields",
            limit: MAX_FORM_FIELDS,
        });
    }
    // `/T` is a text string in most files and a name in others (12.7.3.2);
    // both are the field's partial name. Entries may be indirect.
    let name_part = match document.resolve_shallow(dict.get(b"T"))? {
        Some(Object::String(string)) => crate::caps::text(&string)?,
        Some(Object::Name(name)) => crate::caps::bytes(&name)?,
        _ => String::new(),
    };
    let mut name = prefix;
    if !name.is_empty() && !name_part.is_empty() {
        name.push('.');
    }
    name.push_str(&name_part);
    // The qualified name is what callers store, compare and copy; each
    // ancestor's /T is capped on its own, but 64 levels of 4096-byte parts
    // multiply through a shared field subtree unless the joined name is
    // checked too, as the single-field lookup already does.
    crate::caps::check_text(&name)?;

    let mut inherited = inherited.clone();
    if let Some(kind) = document
        .resolve_shallow(dict.get(b"FT"))?
        .and_then(|value| value.as_name().and_then(FieldKind::from_name))
    {
        inherited.kind = Some(kind);
    }
    if let Some(flags) = document
        .resolve_shallow(dict.get(b"Ff"))?
        .and_then(|value| value.as_integer())
    {
        inherited.flags = Some(flags);
    }
    crate::forms_lookup::inherit_values(document, dict, &mut inherited)?;
    if let Some(Object::String(da)) = document.resolve_shallow(dict.get(b"DA"))? {
        inherited.default_appearance = Some(crate::caps::text(&da)?);
    }
    if let Some(quadding) = document
        .resolve_shallow(dict.get(b"Q"))?
        .and_then(|value| value.as_integer())
    {
        inherited.quadding = Some(quadding);
    }

    // Resolve only an indirect `/Kids` array itself; resolving a direct array
    // would replace each child reference with its dictionary and lose the id
    // the write side needs. Borrow a direct array instead of cloning it.
    let owned_kids;
    let kids: Option<&[Object]> = match dict.get(b"Kids") {
        Some(Object::Array(items)) => Some(items.as_slice()),
        Some(value @ Object::Reference(_)) => {
            owned_kids = match document.resolve(Some(value))? {
                Some(Object::Array(items)) => Some(items),
                _ => None,
            };
            owned_kids.as_deref()
        }
        _ => None,
    };
    let mut kids_widgets = None;
    if let Some(items) = kids {
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/Kids entries",
                limit: 4096,
            });
        }
        if !items.is_empty() {
            if let Some(widgets) = crate::forms_lookup::widget_kids(document, items)? {
                kids_widgets = Some(widgets);
            } else {
                for kid in items {
                    let kid_dict = match document.resolve_shallow(Some(kid))? {
                        Some(Object::Dictionary(dict)) => dict,
                        Some(_) => {
                            return Err(Error::malformed("a /Kids entry is not a dictionary"));
                        }
                        None => return Err(Error::malformed("a /Kids entry is null")),
                    };
                    let mut kid_ids = Vec::with_capacity(ids.len() + 1);
                    if let Some(id) = kid.as_reference() {
                        kid_ids.push(id);
                    }
                    kid_ids.extend_from_slice(ids);
                    collect_fields(
                        document,
                        &kid_dict,
                        name.clone(),
                        &inherited,
                        &kid_ids,
                        depth + 1,
                        out,
                    )?;
                }
                return Ok(());
            }
        }
    }

    // A leaf: record it, and take its widgets. A field whose own dictionary
    // is a widget (the common shape for a single-widget field) is one of
    // them; otherwise the widgets come from `/Kids` widget annotations or
    // `/Widget`.
    let mut widgets = kids_widgets.unwrap_or_default();
    if let Some(widget) = widget_of_dict(document, dict, ids.first().copied())? {
        widgets.push(widget);
    }
    if let Some(reference) = dict.get(b"Widget")
        && let Some(widget) = widget_of(document, reference, reference.as_reference())?
    {
        widgets.push(widget);
    }
    let kind = inherited.kind.ok_or_else(|| {
        Error::malformed("a field dictionary carries no /FT and no ancestor has one")
    })?;
    out.push(Field {
        name,
        kind,
        value: inherited.value,
        default: inherited.default,
        flags: inherited.flags.unwrap_or(0),
        default_appearance: inherited.default_appearance,
        quadding: inherited.quadding.unwrap_or(0),
        ids: ids.to_vec(),
        widgets,
    });
    Ok(())
}

/// Read a `/V` or `/DV` entry into a [`FieldValue`].
pub(crate) fn field_value(document: &Document, value: &Object) -> Result<Option<FieldValue>> {
    crate::forms_lookup::check_array_entries(value, 4096, "a choice field /V array's entries")?;
    match document.resolve_shallow(Some(value))? {
        Some(Object::String(string)) => Ok(Some(FieldValue::Text(crate::caps::text(&string)?))),
        Some(Object::Name(name)) => Ok(Some(FieldValue::Name(crate::caps::bytes(&name)?))),
        Some(Object::Array(items)) => {
            if items.len() > 4096 {
                return Err(Error::TooMany {
                    what: "a choice field /V array's entries",
                    limit: 4096,
                });
            }
            let mut texts = Vec::with_capacity(items.len());
            for item in items {
                match document.resolve_shallow(Some(&item))? {
                    Some(Object::String(string)) => {
                        texts.push(crate::caps::text(&string)?);
                    }
                    Some(Object::Null) | None => {}
                    Some(_) => {
                        return Err(Error::malformed(
                            "a field /V or /DV array holds something that is not a string",
                        ));
                    }
                }
            }
            Ok(Some(FieldValue::Text(
                texts.into_iter().next().unwrap_or_default(),
            )))
        }
        Some(Object::Null) | None => Ok(None),
        Some(_) => Err(Error::malformed(
            "a field /V or /DV is neither a string nor a name",
        )),
    }
}

/// Read one annotation as a [`Widget`], when it is one: `/Subtype /Widget`
/// with a `/Rect`.
pub(crate) fn widget_of(
    document: &Document,
    value: &Object,
    id: Option<ObjectId>,
) -> Result<Option<Widget>> {
    let resolved = document.resolve_shallow(Some(value))?;
    let Some(Object::Dictionary(dict)) = resolved else {
        return Ok(None);
    };
    widget_of_dict(document, &dict, id)
}

/// Read a dictionary that is already resolved as a [`Widget`].
pub(crate) fn widget_of_dict(
    document: &Document,
    dict: &Dictionary,
    id: Option<ObjectId>,
) -> Result<Option<Widget>> {
    let is_widget = match document.resolve_shallow(dict.get(b"Subtype"))? {
        Some(Object::Name(name)) => name.as_slice() == b"Widget",
        _ => false,
    };
    if !is_widget {
        return Ok(None);
    }
    let Some(rect) = dict.get(b"Rect") else {
        return Ok(None);
    };
    let rect = rect_from_array(document, rect)?;
    Ok(Some(Widget {
        dict: dict.clone(),
        id,
        rect,
    }))
}

/// A four-number array as a [`Rect`].
fn rect_from_array(document: &Document, value: &Object) -> Result<Rect> {
    let resolved = document.resolve_shallow(Some(value))?;
    let value = resolved.as_ref().unwrap_or(value);
    let Some(items) = value.as_array() else {
        return Err(Error::malformed("/Rect is not an array"));
    };
    if items.len() != 4 {
        return Err(Error::malformed("/Rect does not hold four numbers"));
    }
    let mut coordinates = [0.0; 4];
    for (slot, item) in coordinates.iter_mut().zip(items) {
        let value = match item {
            Object::Reference(id) => document.with_object(*id, |object| Ok(object.as_real()))?,
            other => other.as_real(),
        };
        *slot = value.ok_or_else(|| Error::malformed("/Rect holds a number that is not"))?;
    }
    Ok(Rect::new(
        coordinates[0],
        coordinates[1],
        coordinates[2],
        coordinates[3],
    ))
}
