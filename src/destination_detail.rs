//! Exact destination view parameters (§12.3.2.2, Table 149).
//!
//! [`Destination`] collapses `/FitH` and `/FitBH` into one kind and drops the
//! view's numeric arguments. The parallel [`DestinationDetail`] keeps the
//! resolved destination together with a [`DestinationViewDetail`] that names
//! the exact fit type and preserves each argument (`None` for a PDF `null`),
//! so a reader can reconstruct the save/restore zoom coordinates and tell
//! the bounding-box forms apart from their page forms.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action::RemoteDestination;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::{Destination, DestinationKind, MAX_DESTINATION_DEPTH, destination_kind};
use crate::object::Object;

/// Largest trailing argument count accepted for an unmodelled view form.
///
/// The known forms take at most four arguments (`/FitR`); an unknown form has
/// no syntax to justify more, so a small bound keeps a huge destination array
/// from being collected into `Vec<Option<f64>>` without limit.
const MAX_UNKNOWN_VIEW_ARGUMENTS: usize = 16;

/// The exact view parameters of an explicit destination (§12.3.2.2, Table 149).
#[derive(Debug, Clone, PartialEq)]
pub struct DestinationViewDetail {
    /// The exact fit type name as the destination array states it, such as
    /// `Fit`, `FitB`, `FitH`, `FitBH`, `FitV`, `FitBV`, `FitR` or `XYZ`, or an
    /// unmodelled name kept verbatim. Non-array destinations report `Unknown`.
    pub form: String,
    /// The trailing view arguments in array order. Each entry is the number
    /// the destination gives, or `None` for a PDF `null`; the count matches
    /// the form's argument syntax.
    pub args: Vec<Option<f64>>,
}

/// A resolved destination together with its exact view parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct DestinationDetail {
    /// The destination resolved through the same rules as [`Destination`].
    pub destination: Destination,
    /// The destination's exact view form and arguments.
    pub view: DestinationViewDetail,
}

/// A named destination together with its exact view parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedDestinationDetail {
    /// The destination's name from `/Dests` or the `/Names` `/Dests` tree.
    pub name: String,
    /// The destination resolved through the same rules as [`Destination`].
    pub destination: Destination,
    /// The destination's exact view form and arguments.
    pub view: DestinationViewDetail,
}

/// A resolved destination with its view parsed, when the view is malformed.
///
/// The outer result holds the destination errors a walk must report before
/// actions; the view error is kept inside so the combined outline projection
/// can report it after action errors.
pub(crate) struct DestinationProjection {
    /// The destination resolved through the same rules as [`Destination`].
    pub(crate) destination: Destination,
    /// The view parameters, or the malformed-view error.
    pub(crate) view: Result<DestinationViewDetail>,
}

/// One bookmark's destination detail and its children, in the same tree shape
/// as [`Document::outlines`].
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineDestinationDetail {
    /// The item's destination detail, or `None` when it carries no destination.
    pub destination: Option<DestinationDetail>,
    /// Child items' destination details, in document order.
    pub children: Vec<OutlineDestinationDetail>,
}

/// A remote `/GoToR` destination together with its explicit view parameters
/// when `/D` is an explicit destination array (§12.6.4.2).
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteDestinationDetail {
    /// The remote destination as [`Action::GoToR`](crate::Action::GoToR) resolves it.
    pub destination: RemoteDestination,
    /// The remote destination array's view form and arguments, or `None` when
    /// `/D` is a page number, a named destination, or not an explicit array.
    pub view: Option<DestinationViewDetail>,
}

impl Document {
    /// Resolve one named destination with its exact view parameters.
    ///
    /// Returns `None` when no named destination has this exact name. Malformed
    /// view argument counts or types are refused with [`Error::Malformed`],
    /// like every other destination resolution error.
    pub fn named_destination_detail(&self, name: &str) -> Result<Option<DestinationDetail>> {
        let Some(value) = self.named_destination_object(name.as_bytes())? else {
            return Ok(None);
        };
        Ok(Some(self.resolve_destination_detail(&value)?))
    }

    /// Every named destination with its exact view parameters, sorted by name.
    ///
    /// Reads the legacy `/Dests` dictionary and the `/Names` `/Dests` name
    /// tree in one pass, returning each entry's name, resolved destination and
    /// view detail without looking each name up again. Returns an empty `Vec`
    /// when the document states none. Malformed destinations and name-tree
    /// nodes are refused in listing order, then malformed views in name order,
    /// matching [`Document::named_destinations`] followed by
    /// [`Document::named_destination_detail`] for each entry.
    pub fn named_destinations_detail(&self) -> Result<Vec<NamedDestinationDetail>> {
        let mut entries: Vec<(String, Destination, Result<DestinationViewDetail>)> = Vec::new();
        self.for_each_named_destination(|name, value| {
            match self.resolve_destination_detail(value) {
                Ok(detail) => entries.push((name, detail.destination, Ok(detail.view))),
                Err(error) => {
                    // A base destination error must surface in listing order;
                    // only a view error is deferred to sorted name order.
                    let destination = self.resolve_destination(value)?;
                    entries.push((name, destination, Err(error)));
                }
            }
            Ok(())
        })?;
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let mut out = Vec::with_capacity(entries.len());
        for (name, destination, view) in entries {
            out.push(NamedDestinationDetail {
                name,
                destination,
                view: view?,
            });
        }
        Ok(out)
    }

    /// Read the view parameters of a remote `/GoToR` destination `/D` array.
    pub(crate) fn remote_destination_view(
        &self,
        value: Option<&Object>,
    ) -> Result<Option<DestinationViewDetail>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let owned;
        let value = match value {
            Object::Reference(_) => {
                owned = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
                &owned
            }
            other => other,
        };
        match value {
            Object::Array(items) => Ok(Some(self.view_from_array(items)?)),
            _ => Ok(None),
        }
    }

    pub(crate) fn resolve_destination_detail(&self, dest: &Object) -> Result<DestinationDetail> {
        self.resolve_destination_detail_depth(dest, 0)
    }

    /// Resolve a destination once, keeping a malformed view's error beside
    /// the resolved page so a single walk can order destination errors first.
    pub(crate) fn resolve_destination_projection(
        &self,
        dest: &Object,
    ) -> Result<DestinationProjection> {
        self.resolve_destination_projection_depth(dest, 0)
    }

    fn resolve_destination_projection_depth(
        &self,
        dest: &Object,
        depth: usize,
    ) -> Result<DestinationProjection> {
        if depth > MAX_DESTINATION_DEPTH {
            return Err(Error::malformed("a destination chain is nested too deeply"));
        }
        match dest {
            Object::Reference(_) => {
                let resolved = self.resolve_shallow(Some(dest))?.unwrap_or(Object::Null);
                self.resolve_destination_projection_depth(&resolved, depth + 1)
            }
            Object::Array(items) => {
                let page_ref = items.first().and_then(|item| match item {
                    Object::Reference(id) => Some(*id),
                    _ => None,
                });
                let kind = match items.get(1) {
                    Some(value) => self
                        .resolve_shallow(Some(value))?
                        .and_then(|value| value.as_name().map(destination_kind))
                        .unwrap_or(DestinationKind::Unknown),
                    None => DestinationKind::Unknown,
                };
                let destination = Destination {
                    page: self.page_index_of(page_ref)?,
                    page_ref,
                    kind,
                };
                Ok(DestinationProjection {
                    destination,
                    view: self.view_from_array(items),
                })
            }
            Object::String(name) => {
                let named = crate::caps::text(name)?.into_bytes();
                let dest_obj = self.named_destination_object(&named)?;
                self.resolve_named_destination_projection(dest_obj, depth + 1)
            }
            Object::Name(name) => {
                let named = crate::caps::bytes(name)?;
                let dest_obj = self.named_destination_object(named.as_bytes())?;
                self.resolve_named_destination_projection(dest_obj, depth + 1)
            }
            _ => Ok(unknown_projection()),
        }
    }

    fn resolve_named_destination_projection(
        &self,
        dest_obj: Option<Object>,
        depth: usize,
    ) -> Result<DestinationProjection> {
        match dest_obj {
            Some(Object::Array(items)) => {
                self.resolve_destination_projection_depth(&Object::Array(items), depth + 1)
            }
            Some(Object::Dictionary(dict)) => match dict.get(b"D") {
                Some(destination) => {
                    self.resolve_destination_projection_depth(destination, depth + 1)
                }
                None => Ok(unknown_projection()),
            },
            Some(value @ (Object::Reference(_) | Object::String(_))) => {
                self.resolve_destination_projection_depth(&value, depth + 1)
            }
            Some(_) | None => Ok(unknown_projection()),
        }
    }

    fn resolve_destination_detail_depth(
        &self,
        dest: &Object,
        depth: usize,
    ) -> Result<DestinationDetail> {
        let projection = self.resolve_destination_projection_depth(dest, depth)?;
        let view = projection.view?;
        Ok(DestinationDetail {
            destination: projection.destination,
            view,
        })
    }

    fn view_from_array(&self, items: &[Object]) -> Result<DestinationViewDetail> {
        let Some(second) = items.get(1) else {
            return Ok(unknown_view());
        };
        let Some(Object::Name(name)) = self.resolve_shallow(Some(second))? else {
            return Ok(unknown_view());
        };
        let form = crate::caps::bytes(&name)?;
        let expected = match form.as_str() {
            "XYZ" => Some(3usize),
            "Fit" | "FitB" => Some(0),
            "FitH" | "FitBH" | "FitV" | "FitBV" => Some(1),
            "FitR" => Some(4),
            _ => None,
        };
        let arguments = &items[2..];
        let Some(expected) = expected else {
            if arguments.len() > MAX_UNKNOWN_VIEW_ARGUMENTS {
                return Err(Error::TooMany {
                    what: "a destination view's arguments",
                    limit: MAX_UNKNOWN_VIEW_ARGUMENTS,
                });
            }
            return Ok(DestinationViewDetail {
                args: self.parse_view_arguments(arguments, true)?,
                form,
            });
        };
        if arguments.len() != expected {
            return Err(Error::malformed(
                "a destination view has the wrong number of arguments",
            ));
        }
        let allow_null = form != "FitR";
        Ok(DestinationViewDetail {
            args: self.parse_view_arguments(arguments, allow_null)?,
            form,
        })
    }

    fn parse_view_arguments(
        &self,
        arguments: &[Object],
        allow_null: bool,
    ) -> Result<Vec<Option<f64>>> {
        let mut args = Vec::with_capacity(arguments.len());
        for argument in arguments {
            let resolved = self
                .resolve_shallow(Some(argument))?
                .unwrap_or(Object::Null);
            let value = match resolved {
                Object::Integer(value) => Some(value as f64),
                Object::Real(value) if value.is_finite() => Some(value),
                Object::Null if allow_null => None,
                Object::Real(_) => {
                    return Err(Error::malformed(
                        "a destination view argument is not a finite number",
                    ));
                }
                _ => {
                    return Err(Error::malformed(
                        "a destination view argument is not a number or null",
                    ));
                }
            };
            args.push(value);
        }
        Ok(args)
    }
}

fn unknown_view() -> DestinationViewDetail {
    DestinationViewDetail {
        form: String::from("Unknown"),
        args: Vec::new(),
    }
}

fn unknown_projection() -> DestinationProjection {
    DestinationProjection {
        destination: Destination {
            page: None,
            page_ref: None,
            kind: DestinationKind::Unknown,
        },
        view: Ok(unknown_view()),
    }
}
