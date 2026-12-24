//! Specifications for authoring new interactive form fields (§12.7.4).
//!
//! The write methods live on [`crate::MutableDocument`]: `add_text_field`,
//! `add_checkbox_field`, `add_radio_group`, `add_choice_field` and
//! `remove_form_field`. Each field is created as an indirect widget annotation
//! with a generated `/AP /N` appearance, registered in the catalog's
//! `/AcroForm /Fields` array and appended to its page's `/Annots` array.

use alloc::string::String;
use alloc::vec::Vec;

use crate::forms::ChoiceOption;
use crate::page::Rect;

/// Options for [`MutableDocument::add_text_field`](crate::MutableDocument::add_text_field).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextFieldSpec {
    /// Partial field name; must not be empty or contain a `.`. A field with
    /// the same fully-qualified name is refused.
    pub name: String,
    /// Initial `/V` text; `None` writes an empty value.
    pub value: Option<String>,
    /// Optional `/TU` tooltip shown to users.
    pub tooltip: Option<String>,
    /// Set `/Ff` bit 13: the field accepts multiple lines.
    pub multiline: bool,
    /// Set `/Ff` bit 14: the field masks its value as a password.
    pub password: bool,
    /// Set `/Ff` bit 1: the field is read-only.
    pub read_only: bool,
    /// Set `/Ff` bit 2: the field is required.
    pub required: bool,
    /// Optional positive `/MaxLen` text limit.
    pub max_length: Option<i64>,
    /// Optional `/DA` default appearance string; `None` writes
    /// `/Helv 12 Tf 0 g`.
    pub default_appearance: Option<String>,
}

/// Options for
/// [`MutableDocument::add_signature_field`](crate::MutableDocument::add_signature_field).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignatureFieldSpec {
    /// Partial field name; must not be empty or contain a `.`. A field with
    /// the same fully-qualified name is refused.
    pub name: String,
    /// Optional `/TU` tooltip shown to users.
    pub tooltip: Option<String>,
    /// Set `/Ff` bit 1: the field is read-only.
    pub read_only: bool,
    /// Set `/Ff` bit 2: the field is required.
    pub required: bool,
}

/// Options for
/// [`MutableDocument::add_checkbox_field`](crate::MutableDocument::add_checkbox_field).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckboxFieldSpec {
    /// Partial field name; must not be empty or contain a `.`. A field with
    /// the same fully-qualified name is refused.
    pub name: String,
    /// The `On` state name written into `/AP /N` (defaults to `"Yes"`). It
    /// must be a valid PDF name and must not be `"Off"`.
    pub export_value: String,
    /// Whether the field starts checked (`/V` and `/AS` name `export_value`).
    pub checked: bool,
    /// Optional `/TU` tooltip shown to users.
    pub tooltip: Option<String>,
    /// Set `/Ff` bit 1: the field is read-only.
    pub read_only: bool,
    /// Set `/Ff` bit 2: the field is required.
    pub required: bool,
}

impl Default for CheckboxFieldSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            export_value: String::from("Yes"),
            checked: false,
            tooltip: None,
            read_only: false,
            required: false,
        }
    }
}

/// One widget of a radio button group authored by
/// [`MutableDocument::add_radio_group`](crate::MutableDocument::add_radio_group).
#[derive(Debug, Clone, PartialEq)]
pub struct RadioOption {
    /// The widget's rectangle in page user space.
    pub rect: Rect,
    /// The export state this widget selects; must be a valid PDF name other
    /// than `"Off"` and unique within the group.
    pub export_value: String,
}

/// Options for
/// [`MutableDocument::add_radio_group`](crate::MutableDocument::add_radio_group).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RadioGroupSpec {
    /// Partial field name; must not be empty or contain a `.`. A field with
    /// the same fully-qualified name is refused.
    pub name: String,
    /// One widget per export state, in page `/Annots` order. Must be non-empty.
    pub options: Vec<RadioOption>,
    /// Export value selected initially, or `"Off"`/`None` for no selection.
    pub selected: Option<String>,
    /// Optional `/TU` tooltip shown to users.
    pub tooltip: Option<String>,
    /// Set `/Ff` bit 1: the group is read-only.
    pub read_only: bool,
    /// Set `/Ff` bit 2: the group is required.
    pub required: bool,
}

/// Options for
/// [`MutableDocument::add_choice_field`](crate::MutableDocument::add_choice_field).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChoiceFieldSpec {
    /// Partial field name; must not be empty or contain a `.`. A field with
    /// the same fully-qualified name is refused.
    pub name: String,
    /// The `/Opt` options, in order; must be non-empty with unique exports.
    pub options: Vec<ChoiceOption>,
    /// Selected export values (or display strings); empty selects nothing. A
    /// non-editable field refuses a value that matches no option.
    pub selected: Vec<String>,
    /// Set `/Ff` bit 18: a combo box rather than a list box.
    pub combo: bool,
    /// Set `/Ff` bit 22: allow multiple selections.
    pub multi_select: bool,
    /// Set `/Ff` bit 19: allow a literal value not in `/Opt` (requires
    /// `combo`).
    pub editable: bool,
    /// Optional `/TU` tooltip shown to users.
    pub tooltip: Option<String>,
    /// Set `/Ff` bit 1: the field is read-only.
    pub read_only: bool,
    /// Set `/Ff` bit 2: the field is required.
    pub required: bool,
    /// Optional `/DA` default appearance string; `None` writes
    /// `/Helv 12 Tf 0 g`.
    pub default_appearance: Option<String>,
}

/// Options for
/// [`MutableDocument::add_push_button_field`](crate::MutableDocument::add_push_button_field).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushButtonSpec {
    /// Partial field name; must not be empty or contain a `.`. A field with
    /// the same fully-qualified name is refused.
    pub name: String,
    /// Optional `/MK /CA` caption drawn on the button.
    pub caption: Option<String>,
    /// Optional `/TU` tooltip shown to users.
    pub tooltip: Option<String>,
    /// Set `/Ff` bit 1: the field is read-only.
    pub read_only: bool,
    /// Set `/Ff` bit 2: the field is required.
    pub required: bool,
}
