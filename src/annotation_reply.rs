//! Annotation reply threading (`/IRT` and `/RT`, §12.5.3 Table 166).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

/// How a reply relates to the annotation it answers (`/RT`, §12.5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReplyKind {
    /// `/R`: a reply to the target annotation (the default).
    #[default]
    Reply,
    /// `/G`: grouped with the target annotation.
    Group,
}

impl ReplyKind {
    /// The `/RT` name this kind is written as.
    pub fn as_name(&self) -> &'static str {
        match self {
            Self::Reply => "R",
            Self::Group => "G",
        }
    }
}

/// One annotation's `/IRT` reply target and `/RT` relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationReply {
    /// The object id named by `/IRT`.
    pub target: ObjectId,
    /// The target's index among the page's annotations when it is on the same
    /// page.
    pub target_index: Option<usize>,
    /// The `/RT` relation, defaulting to [`ReplyKind::Reply`] when absent.
    pub kind: ReplyKind,
}

impl Document {
    /// The `/IRT` reply links of page `index`'s annotations, in `/Annots`
    /// order.
    ///
    /// Each entry is `None` when the annotation carries no `/IRT`. A `/IRT`
    /// that is not an indirect reference or a `/RT` that is neither `R` nor
    /// `G` is refused as malformed.
    pub fn page_annotation_replies(&self, index: usize) -> Result<Vec<Option<AnnotationReply>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in &entries {
            let Some(value) = dict.get(b"IRT") else {
                out.push(None);
                continue;
            };
            let target = match value {
                Object::Reference(id) => *id,
                Object::Null => {
                    out.push(None);
                    continue;
                }
                _ => {
                    return Err(Error::malformed(
                        "an annotation /IRT must be an indirect reference",
                    ));
                }
            };
            let kind = match dict.get(b"RT") {
                None => ReplyKind::Reply,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => ReplyKind::Reply,
                    Some(Object::Name(name)) if name.as_slice() == b"R" => ReplyKind::Reply,
                    Some(Object::Name(name)) if name.as_slice() == b"G" => ReplyKind::Group,
                    Some(_) => {
                        return Err(Error::malformed("an annotation /RT must be R or G"));
                    }
                },
            };
            let target_index = entries.iter().position(|(id, _)| *id == Some(target));
            out.push(Some(AnnotationReply {
                target,
                target_index,
                kind,
            }));
        }
        Ok(out)
    }
}
