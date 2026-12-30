//! Writing [`Action`] values into `/AA` and `/OpenAction` dictionaries (§12.6).

use alloc::vec::Vec;

use crate::action::{Action, RemoteDestination};
use crate::error::{Error, Result};
use crate::navigate::DestinationKind;
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;

/// Most field names one `/Hide` action may carry, matching the reader.
pub(crate) const MAX_ACTION_FIELDS: usize = 4096;

/// The page an action's `/GoTo` destination names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PageTarget {
    pub(crate) id: ObjectId,
    pub(crate) media_box: Option<Rect>,
}

pub(crate) fn checked_text(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn checked_non_empty(text: &str, what: &'static str) -> Result<Object> {
    if text.is_empty() {
        return Err(Error::malformed(what));
    }
    checked_text(text)
}

fn destination_items(target: PageTarget, kind: DestinationKind) -> Result<Vec<Object>> {
    let mut items = alloc::vec![Object::Reference(target.id)];
    match kind {
        DestinationKind::Fit => items.push(Object::name("Fit")),
        DestinationKind::FitHorizontally => {
            items.push(Object::name("FitH"));
            items.push(Object::Null);
        }
        DestinationKind::FitVertically => {
            items.push(Object::name("FitV"));
            items.push(Object::Null);
        }
        DestinationKind::FitRectangle => {
            let rect = target
                .media_box
                .ok_or_else(|| Error::malformed("a /FitR destination needs a page media box"))?;
            items.push(Object::name("FitR"));
            items.extend([
                Object::Real(rect.x0),
                Object::Real(rect.y0),
                Object::Real(rect.x1),
                Object::Real(rect.y1),
            ]);
        }
        DestinationKind::Xyz => {
            items.push(Object::name("XYZ"));
            items.extend([Object::Null, Object::Null, Object::Null]);
        }
        DestinationKind::Unknown => {
            return Err(Error::malformed(
                "a destination needs a known kind to be written",
            ));
        }
    }
    Ok(items)
}

pub(crate) fn remote_destination(destination: &RemoteDestination) -> Result<Object> {
    match (destination.page, destination.name.as_deref()) {
        (Some(page), None) => {
            let page = i64::try_from(page)
                .map_err(|_| Error::malformed("a remote destination page is too large"))?;
            let mut items = alloc::vec![Object::Integer(page)];
            match destination.kind {
                DestinationKind::Fit => items.push(Object::name("Fit")),
                DestinationKind::FitHorizontally => {
                    items.push(Object::name("FitH"));
                    items.push(Object::Null);
                }
                DestinationKind::FitVertically => {
                    items.push(Object::name("FitV"));
                    items.push(Object::Null);
                }
                DestinationKind::Xyz => {
                    items.push(Object::name("XYZ"));
                    items.extend([Object::Null, Object::Null, Object::Null]);
                }
                DestinationKind::FitRectangle | DestinationKind::Unknown => {
                    return Err(Error::malformed(
                        "a remote /GoToR destination needs a known kind other than /FitR",
                    ));
                }
            }
            Ok(Object::Array(items))
        }
        (None, Some(name)) => checked_non_empty(name, "a remote destination name is empty"),
        (None, None) => Err(Error::malformed(
            "a /GoToR action needs a remote page or name",
        )),
        (Some(_), Some(_)) => Err(Error::malformed(
            "a remote destination cannot name both a page and a name",
        )),
    }
}

/// Serialize `action` into an action dictionary (§12.6), resolving a `/GoTo`
/// page through `page`.
pub(crate) fn action_object<F>(action: &Action, page: F) -> Result<Object>
where
    F: Fn(usize) -> Result<PageTarget>,
{
    let mut dict = Dictionary::new();
    match action {
        Action::Uri(uri) => {
            dict.insert("S", Object::name("URI"));
            dict.insert("URI", checked_text(uri)?);
        }
        Action::GoTo(destination) => {
            let index = destination
                .page
                .ok_or_else(|| Error::malformed("a /GoTo action needs a page"))?;
            let target = page(index)?;
            dict.insert("S", Object::name("GoTo"));
            dict.insert(
                "D",
                Object::Array(destination_items(target, destination.kind)?),
            );
        }
        Action::GoToR {
            file,
            destination,
            new_window,
        } => {
            dict.insert("S", Object::name("GoToR"));
            dict.insert(
                "F",
                checked_non_empty(file, "a /GoToR action needs a file name")?,
            );
            dict.insert("D", remote_destination(destination)?);
            if *new_window {
                dict.insert("NewWindow", Object::Boolean(true));
            }
        }
        Action::Launch { file } => {
            dict.insert("S", Object::name("Launch"));
            dict.insert(
                "F",
                checked_non_empty(file, "a /Launch action needs a file name")?,
            );
        }
        Action::Thread { file, thread } => {
            dict.insert("S", Object::name("Thread"));
            if let Some(file) = file {
                dict.insert(
                    "F",
                    checked_non_empty(file, "a /Thread action file is empty")?,
                );
            }
            let mut thread_dict = Dictionary::new();
            if let Some(thread) = thread {
                thread_dict.insert("I", checked_text(thread)?);
            }
            dict.insert("D", Object::Dictionary(thread_dict));
        }
        Action::Hide { fields, hidden } => {
            dict.insert("S", Object::name("Hide"));
            if fields.len() > MAX_ACTION_FIELDS {
                return Err(Error::TooMany {
                    what: "a /Hide action's /T entries",
                    limit: MAX_ACTION_FIELDS,
                });
            }
            if !fields.is_empty() {
                let mut items = Vec::with_capacity(fields.len());
                for field in fields {
                    items.push(checked_text(field)?);
                }
                dict.insert("T", Object::Array(items));
            }
            dict.insert("H", Object::Boolean(*hidden));
        }
        Action::Named(name) => {
            if name.is_empty() {
                return Err(Error::malformed("a /Named action needs a name"));
            }
            crate::caps::check_text(name)?;
            dict.insert("S", Object::name("Named"));
            dict.insert("N", Object::Name(name.as_bytes().to_vec()));
        }
        Action::Other(_) => {
            return Err(Error::Unsupported {
                what: "writing an action this reader does not model",
            });
        }
    }
    Ok(Object::Dictionary(dict))
}
