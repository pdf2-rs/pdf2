//! The structure tree: tagged PDF's document model (14.7).
//!
//! A tagged document carries a `/StructTreeRoot` in its catalog: a tree of
//! structure elements (`/StructElem`) that says what the page's content *means*
//! — a paragraph, a heading, a table cell — independently of the content stream
//! that paints it. Each element names its type with `/S`, may carry replacement
//! text (`/ActualText`), alternative text (`/Alt`), a language (`/Lang`), and
//! points at its children with `/K`. A page links into that tree through its
//! `/StructParents` integer, which indexes the root's `/ParentTree`.
//!
//! This module reads the tree so a caller can walk it: [`Document::structure_tree`]
//! gives the root and [`Document::is_tagged`] says whether the document is tagged
//! at all. It does not change rendering or extraction — a tagged file paints and
//! extracts the same either way — it exposes the meaning layer the PDF/UA
//! conformance rules are written against.
use crate::document::Document;
use crate::error::Result;
use crate::object::{Dictionary, Object, ObjectId};
use alloc::string::String;
use alloc::vec::Vec;
/// How deep the `/K` descent goes before it is refused. A real structure tree
/// is shallow (a few dozen levels); this only stops a crafted `/K` cycle from
/// overflowing the stack, so it is kept low enough that 512 nested frames —
/// each holding a `StructNode` and a `Vec<StructChild>` — fit a default stack.
const MAX_STRUCT_DEPTH: usize = 128;
/// How many structure elements and `/K` entries one tree may hold before the
/// walk is refused. A shared subtree repeated through several parents can
/// otherwise multiply exponentially with depth even with the object limit
/// intact; real tagged documents are far smaller than this.
const MAX_STRUCT_NODES: usize = 65_536;
/// One structure element of the document's `/StructTreeRoot` (14.7.3).
///
/// A node is either an *element* — it has an `/S` type and a `/K` of children —
/// or a *marker* / content reference, which points back at the page content it
/// describes rather than owning children. [`StructNode::is_element`] tells the
/// two apart.
#[derive(Debug, Clone)]
pub struct StructNode {
    /// The object id this node was read from, when it is an indirect object.
    /// `None` for a node written inline inside its parent's `/K` array.
    pub id: Option<ObjectId>,
    /// The element's type, `/S` — for example `Document`, `H1`, `P`, `Span`,
    /// `Table`, `TR`, `TD`. `None` for a marker node, which has no type.
    pub kind: Option<String>,
    /// Replacement text (`/ActualText`, 14.9.4): what a screen reader says in
    /// place of the page's own glyphs, for example a ligature or a ligature's
    /// expansion.
    pub actual_text: Option<String>,
    /// Alternative text (`/Alt`, 14.8.3): a text equivalent for a figure or
    /// another non-text element.
    pub alt_text: Option<String>,
    /// The element's language (`/Lang`), inherited from an ancestor that names
    /// one when the element itself does not.
    pub language: Option<String>,
    /// The element's children (`/K`): a mix of nested [`StructNode`]s and the
    /// integer page-content references that tie the tree back to marked content.
    /// Empty for a leaf.
    pub children: Vec<StructChild>,
}
/// One entry of a structure element's `/K` array (14.7.4).
///
/// `/K` is a homogeneous-or-mixed array: each entry is either another structure
/// element, a page-content integer reference (an index into the page's
/// `/StructParents` sequence), or a marked-content reference (`MCR`) naming a
/// content mark. This model keeps the element and integer forms, which are the
/// ones a structural walk needs; an `MCR` is reported as [`StructChild::Marked`].
#[derive(Debug, Clone)]
pub enum StructChild {
    /// A nested structure element.
    Element(StructNode),
    /// A page-content integer reference: the index of a marked-content sequence
    /// in the page's content, used to place an element's text.
    Content(usize),
    /// A marked-content reference (`MCR`): a name that refers to a mark defined
    /// elsewhere in the page's content.
    Marked(String),
}
impl StructChild {
    /// Whether this child is a content integer reference to `index`.
    pub fn is_content(&self, index: usize) -> bool {
        matches!(self, StructChild::Content(value) if *value == index)
    }
    /// The nested element, when this child is one.
    pub fn as_element(&self) -> Option<&StructNode> {
        match self {
            StructChild::Element(node) => Some(node),
            _ => None,
        }
    }
}
impl StructNode {
    /// Whether this node is a structure *element* (it has an `/S` type).
    ///
    /// A marker node — one that only points at content — has no type and is not
    /// an element.
    pub fn is_element(&self) -> bool {
        self.kind.is_some()
    }
}
/// The structure tree of a document, or `None` when it is not tagged.
///
/// A document that carries no `/StructTreeRoot` in its catalog is simply not
/// tagged: this is `None`, not an error. A catalog that *does* carry a
/// `/StructTreeRoot` which is not a dictionary is an error.
impl Document {
    /// The root structure element, when the document is tagged.
    ///
    /// The root is the catalog's `/StructTreeRoot`, read as a [`StructNode`].
    /// `None` means the document is not tagged.
    pub fn structure_tree(&self) -> Result<Option<StructNode>> {
        let Some(root_id) = root_id(self) else {
            return Ok(None);
        };
        let Some(root) = self.with_object(root_id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"StructTreeRoot").cloned()))
        })?
        else {
            return Ok(None);
        };
        let dict = match root {
            Object::Dictionary(dict) => dict,
            Object::Reference(_) => match self.resolve(Some(&root))?.unwrap_or(Object::Null) {
                Object::Dictionary(dict) => dict,
                Object::Null => return Ok(None),
                _ => {
                    return Err(crate::Error::malformed(
                        "the catalog's /StructTreeRoot is not a dictionary",
                    ));
                }
            },
            Object::Null => return Ok(None),
            _ => {
                return Err(crate::Error::malformed(
                    "the catalog's /StructTreeRoot is not a dictionary",
                ));
            }
        };
        if dict.entries().len() > 4096 {
            return Err(crate::Error::TooMany {
                what: "/StructTreeRoot entries",
                limit: 4096,
            });
        }
        let mut nodes = 0;
        Ok(Some(
            self.read_struct_node(None, &dict, 0, &mut nodes, None)?,
        ))
    }
    /// Whether `/MarkInfo` declares the document tagged.
    ///
    /// A tagged document sets `/MarkInfo /Marked true`; the flag is advisory, so
    /// this is `false` both when the catalog has no `/MarkInfo` and when it
    /// carries `/Marked false`.
    pub fn is_tagged(&self) -> Result<bool> {
        let Some(root_id) = root_id(self) else {
            return Ok(false);
        };
        let Some(info) = self.with_object(root_id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"MarkInfo").cloned()))
        })?
        else {
            return Ok(false);
        };
        let dict = match info {
            Object::Dictionary(dict) => dict,
            Object::Reference(_) => match self.resolve(Some(&info))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => return Ok(false),
            },
            _ => return Ok(false),
        };
        if dict.entries().len() > 4096 {
            return Err(crate::Error::TooMany {
                what: "/MarkInfo entries",
                limit: 4096,
            });
        }
        let Some(value) = dict.get(b"Marked") else {
            return Ok(false);
        };
        match self.resolve(Some(value))? {
            Some(Object::Boolean(marked)) => Ok(marked),
            _ => Err(crate::Error::malformed("MarkInfo /Marked not boolean")),
        }
    }
    /// Read one structure element from its dictionary.
    ///
    /// `depth` bounds the `/K` descent: a crafted tree can point a `/K` entry
    /// back at one of its own ancestors, and the object cache only stops a
    /// re-*parse*, not this recursion, so an unbounded `/K` cycle would
    /// overflow the stack. The real tree is shallow; this is far above it.
    fn read_struct_node(
        &self,
        id: Option<ObjectId>,
        dict: &Dictionary,
        depth: usize,
        nodes: &mut usize,
        inherited_language: Option<&str>,
    ) -> Result<StructNode> {
        if depth > MAX_STRUCT_DEPTH {
            return Err(crate::Error::malformed(
                "structure tree /K nested too deeply",
            ));
        }
        *nodes += 1;
        if *nodes > MAX_STRUCT_NODES {
            return Err(crate::Error::TooMany {
                what: "structure tree nodes",
                limit: MAX_STRUCT_NODES,
            });
        }
        if dict.entries().len() > 4096 {
            return Err(crate::Error::TooMany {
                what: "structure element entries",
                limit: 4096,
            });
        }
        let kind = match self.resolve(dict.get(b"S"))? {
            Some(Object::Name(name)) => Some(String::from_utf8_lossy(&name).into_owned()),
            _ => None,
        };
        let actual_text = string_property(self, dict, b"ActualText")?;
        let alt_text = string_property(self, dict, b"Alt")?;
        let language = match string_property(self, dict, b"Lang")? {
            Some(language) => Some(language),
            None => inherited_language.map(String::from),
        };
        let children = match dict.get(b"K") {
            Some(k) => self.read_struct_children(k, depth + 1, nodes, language.as_deref())?,
            None => Vec::new(),
        };
        Ok(StructNode {
            id,
            kind,
            actual_text,
            alt_text,
            language,
            children,
        })
    }
    /// Read a `/K` array into its children.
    ///
    /// `/K` may be a single object or an array; each entry is a structure
    /// element (reference or inline dictionary), a content integer, or an `MCR`
    /// name.
    fn read_struct_children(
        &self,
        k: &Object,
        depth: usize,
        nodes: &mut usize,
        inherited_language: Option<&str>,
    ) -> Result<Vec<StructChild>> {
        if let Object::Array(items) = k {
            return self.read_struct_items(items, depth, nodes, inherited_language);
        }
        // A `/K` may itself be an indirect array; resolve it, but keep a
        // direct element reference intact so its object id is preserved.
        if matches!(k, Object::Reference(_))
            && let Some(Object::Array(items)) = self.resolve(Some(k))?
        {
            return self.read_struct_items(&items, depth, nodes, inherited_language);
        }
        self.read_struct_items(core::slice::from_ref(k), depth, nodes, inherited_language)
    }
    fn read_struct_items(
        &self,
        items: &[Object],
        depth: usize,
        nodes: &mut usize,
        inherited_language: Option<&str>,
    ) -> Result<Vec<StructChild>> {
        if items.len() > MAX_STRUCT_NODES.saturating_sub(*nodes) {
            return Err(crate::Error::TooMany {
                what: "structure tree nodes",
                limit: MAX_STRUCT_NODES,
            });
        }
        let mut children = Vec::with_capacity(items.len());
        for item in items {
            match item {
                Object::Integer(index) if *index >= 0 => {
                    children.push(StructChild::Content(*index as usize));
                }
                Object::Name(name) => {
                    children.push(StructChild::Marked(
                        String::from_utf8_lossy(name).into_owned(),
                    ));
                }
                Object::Reference(id) => match self.get_object(*id)? {
                    Object::Dictionary(dict) => {
                        children.push(StructChild::Element(self.read_struct_node(
                            Some(*id),
                            &dict,
                            depth,
                            nodes,
                            inherited_language,
                        )?));
                    }
                    _ => {
                        return Err(crate::Error::malformed(
                            "a /K entry is not a structure element",
                        ));
                    }
                },
                Object::Dictionary(dict) => {
                    children.push(StructChild::Element(self.read_struct_node(
                        None,
                        dict,
                        depth,
                        nodes,
                        inherited_language,
                    )?));
                }
                _ => {
                    return Err(crate::Error::malformed(
                        "a /K entry is not a structure element, integer or name",
                    ));
                }
            }
        }
        Ok(children)
    }
}
/// Read a string property (`/ActualText`, `/Alt`, `/Lang`), resolving a
/// reference and decoding through the string rule (7.9.2).
fn root_id(document: &Document) -> Option<ObjectId> {
    match document.trailer().get(b"Root") {
        Some(Object::Reference(id)) => Some(*id),
        _ => None,
    }
}

fn string_property(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve(Some(value))?.unwrap_or(Object::Null) {
        Object::String(string) => Ok(Some(string.text_value())),
        Object::Null => Ok(None),
        _ => Err(crate::Error::malformed("a structure string property")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal tagged document assembled around `(number, body)` pairs, with
    /// a correct classic xref. The catalog points at a `/StructTreeRoot` whose
    /// root is a `/Document` with an `H1` (content reference) and a `P` that
    /// carries `/Alt` and `/Lang` and owns a `/Span` with `/ActualText`.
    fn tagged() -> Document {
        let objects: &[(u32, &str)] = &[
            (
                1,
                "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 3 0 R \
/MarkInfo << /Marked true >> >>",
            ),
            (2, "<< /Type /Pages /Kids [4 0 R] /Count 1 >>"),
            (3, "<< /Type /StructTreeRoot /K [5 0 R 6 0 R] >>"),
            (
                4,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
/StructParents 0 >>",
            ),
            (5, "<< /S /H1 /K [0] >>"),
            (6, "<< /S /P /Alt (A paragraph) /Lang (en-GB) /K [7 0 R] >>"),
            (7, "<< /S /Span /ActualText (replaced) /K [0] >>"),
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (number, body) in objects {
            offsets.push((*number, out.len()));
            out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 8\n0000000000 65535 f \n");
        // Rows must appear in object-number order.
        for number in 1..=7u32 {
            let offset = offsets.iter().find(|(n, _)| *n == number).unwrap().1;
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(b"trailer\n<< /Size 8 /Root 1 0 R >>\n");
        out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
        Document::open(out).expect("tagged document opens")
    }

    #[test]
    fn the_root_reads_its_type_and_children() {
        let document = tagged();
        assert!(document.is_tagged().expect("tagged"));
        // The root node is the /StructTreeRoot dictionary itself; its /K holds
        // the top-level elements (here H1 and P).
        let root = document.structure_tree().expect("tree").expect("root");
        assert!(root.kind.is_none(), "the tree root carries no /S");
        assert_eq!(root.children.len(), 2, "the root owns H1 and P");
        let h1 = root.children[0].as_element().expect("H1");
        assert_eq!(h1.kind.as_deref(), Some("H1"));
        assert!(h1.children[0].is_content(0));
    }

    #[test]
    fn a_string_property_is_decoded() {
        let document = tagged();
        let root = document.structure_tree().expect("tree").expect("root");
        let p = root.children[1].as_element().expect("P");
        assert_eq!(p.alt_text.as_deref(), Some("A paragraph"));
        assert_eq!(p.language.as_deref(), Some("en-GB"));
        let span = p.children[0].as_element().expect("Span");
        assert_eq!(span.actual_text.as_deref(), Some("replaced"));
        assert_eq!(span.language.as_deref(), Some("en-GB"));
    }

    #[test]
    fn a_repeated_structure_subtree_is_refused_not_multiplied() {
        // Every element points at the same child twice, 20 levels deep: 2^20
        // nodes if followed literally. The total-node ceiling must stop the
        // walk long before allocating the tree.
        let levels = 20_u32;
        let mut objects: Vec<(u32, String)> = vec![
            (
                1,
                "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 3 0 R >>".into(),
            ),
            (2, "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".into()),
            (3, "<< /Type /StructTreeRoot /K [5 0 R] >>".into()),
            (
                4,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".into(),
            ),
        ];
        for level in 0..levels {
            let number = 5 + level;
            let body = if level + 1 < levels {
                let child = number + 1;
                format!("<< /S /P /K [{child} 0 R {child} 0 R] >>")
            } else {
                "<< /S /P /K [0] >>".into()
            };
            objects.push((number, body));
        }
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (number, body) in &objects {
            offsets.push(out.len());
            out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
        }
        let xref = out.len();
        let last = u32::try_from(objects.len()).expect("small");
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", last + 1).as_bytes());
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {} /Root 1 0 R >>\n", last + 1).as_bytes(),
        );
        out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
        let document = Document::open(out).expect("opens");
        let error = document
            .structure_tree()
            .expect_err("the repeated tree is refused");
        assert!(
            matches!(
                error,
                crate::Error::TooMany {
                    what: "structure tree nodes",
                    ..
                }
            ),
            "{error:?}"
        );
    }

    fn marked_document(marked: &str) -> Document {
        let objects: &[(u32, &str)] = &[
            (
                1,
                "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked 4 0 R >> >>",
            ),
            (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>"),
            (4, marked),
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (number, body) in objects {
            offsets.push((*number, out.len()));
            out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
        for number in 1..=4u32 {
            let offset = offsets.iter().find(|(n, _)| *n == number).unwrap().1;
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(b"trailer\n<< /Size 5 /Root 1 0 R >>\n");
        out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
        Document::open(out).expect("opens")
    }

    #[test]
    fn an_indirect_marked_flag_is_resolved() {
        assert!(marked_document("true").is_tagged().expect("true"));
        assert!(!marked_document("false").is_tagged().expect("false"));
    }

    #[test]
    fn an_untagged_document_has_no_structure_tree() {
        // The same document without /StructTreeRoot or /MarkInfo.
        let objects: &[(u32, &str)] = &[
            (1, "<< /Type /Catalog /Pages 2 0 R >>"),
            (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>"),
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (number, body) in objects {
            offsets.push((*number, out.len()));
            out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        for number in 1..=3u32 {
            let offset = offsets.iter().find(|(n, _)| *n == number).unwrap().1;
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(b"trailer\n<< /Size 4 /Root 1 0 R >>\n");
        out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
        let document = Document::open(out).expect("opens");
        assert!(!document.is_tagged().expect("untagged"));
        assert!(document.structure_tree().expect("tree").is_none());
    }
}
