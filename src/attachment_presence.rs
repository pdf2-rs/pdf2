//! Whether the catalog declares any embedded files.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::{MAX_NAME_TREE_NODES, MAX_OUTLINE_DEPTH};
use crate::object::{Dictionary, Object};

impl Document {
    /// Whether the catalog's `/Names` `/EmbeddedFiles` name tree holds at least
    /// one file specification.
    ///
    /// Stops at the first `/Filespec` reference that resolves to a dictionary,
    /// so it does not decode or build every entry in the tree. A malformed tree
    /// encountered before that point fails with the same error as
    /// [`Document::embedded_files`], including the node and depth caps.
    pub fn has_attachments(&self) -> Result<bool> {
        let Some(tree) = self.embedded_files_tree()? else {
            return Ok(false);
        };
        let mut nodes = 0;
        self.name_tree_has_file(&tree, 0, &mut nodes)
    }

    /// Whether `tree` contains at least one resolvable `/Filespec`, stopping at
    /// the first one.
    fn name_tree_has_file(
        &self,
        tree: &Dictionary,
        depth: usize,
        nodes: &mut usize,
    ) -> Result<bool> {
        if depth > MAX_OUTLINE_DEPTH {
            return Err(Error::malformed("a name tree is nested too deeply"));
        }
        *nodes += 1;
        if *nodes > MAX_NAME_TREE_NODES {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        let owned_names;
        let names: Option<&[Object]> = match tree.get(b"Names") {
            Some(Object::Array(entries)) => Some(entries.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_names = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(entries)) => Some(entries),
                    _ => None,
                };
                owned_names.as_deref()
            }
            _ => None,
        };
        if let Some(entries) = names {
            let pairs = entries.len().div_ceil(2);
            if pairs > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            *nodes += pairs;
            for pair in entries.chunks(2) {
                let Some(key) = pair.first() else {
                    continue;
                };
                let Some(value) = pair.get(1) else {
                    continue;
                };
                // Decode the key under the same cap as `embedded_files` so an
                // oversized name still fails before the entry is inspected.
                match key {
                    Object::String(string) => {
                        crate::caps::text(string)?;
                    }
                    _ => {
                        if let Some(Object::String(string)) = self.resolve_shallow(Some(key))? {
                            crate::caps::text(&string)?;
                        }
                    }
                }
                if !matches!(value, Object::Reference(_)) {
                    return Err(Error::malformed(
                        "an /EmbeddedFiles name-tree entry is not an indirect reference",
                    ));
                }
                if matches!(
                    self.resolve_shallow(Some(value))?,
                    Some(Object::Dictionary(_))
                ) {
                    return Ok(true);
                }
            }
        }
        let owned_kids;
        let kids: Option<&[Object]> = match tree.get(b"Kids") {
            Some(Object::Array(entries)) => Some(entries.as_slice()),
            Some(value @ Object::Reference(_)) => {
                owned_kids = match self.resolve_shallow(Some(value))? {
                    Some(Object::Array(entries)) => Some(entries),
                    _ => None,
                };
                owned_kids.as_deref()
            }
            _ => None,
        };
        if let Some(kids) = kids {
            if kids.len() > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            for kid in kids {
                let resolved = self.resolve_shallow(Some(kid))?;
                if let Some(Object::Dictionary(child)) = resolved
                    && self.name_tree_has_file(&child, depth + 1, nodes)?
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf(objects: &[String]) -> Vec<u8> {
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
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

    fn with_document<R>(objects: &[String], f: impl FnOnce(&Document) -> R) -> R {
        let bytes = pdf(objects);
        let document = Document::open(bytes.as_slice()).expect("opens");
        f(&document)
    }

    fn pages() -> String {
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned()
    }

    #[test]
    fn absent_names_and_embedded_files_are_false() {
        for catalog in [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Catalog /Pages 2 0 R /Names null >>",
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles null >> >>",
        ] {
            let objects = [catalog.to_owned(), pages()];
            with_document(&objects, |document| {
                assert!(!document.has_attachments().expect("check"), "{catalog}");
            });
        }
    }

    #[test]
    fn empty_trees_are_false() {
        for catalog in [
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << >> >> >>",
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [] >> >> >>",
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Kids [] >> >> >>",
        ] {
            let objects = [catalog.to_owned(), pages()];
            with_document(&objects, |document| {
                assert!(!document.has_attachments().expect("check"), "{catalog}");
            });
        }
    }

    #[test]
    fn flat_and_nested_file_specs_are_true() {
        let flat = [
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 3 0 R] >> >> >>".to_owned(),
            pages(),
            "<< /Type /Filespec /F (a.txt) >>".to_owned(),
        ];
        with_document(&flat, |document| {
            assert!(document.has_attachments().expect("check"));
        });

        let nested = [
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 3 0 R >> >>".to_owned(),
            pages(),
            "<< /Kids [4 0 R] >>".to_owned(),
            "<< /Names [(a.txt) 5 0 R] >>".to_owned(),
            "<< /Type /Filespec /F (a.txt) >>".to_owned(),
        ];
        with_document(&nested, |document| {
            assert!(document.has_attachments().expect("check"));
        });
    }

    #[test]
    fn unresolved_specs_are_skipped() {
        let none = [
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 3 0 R] >> >> >>".to_owned(),
            pages(),
            "null".to_owned(),
        ];
        with_document(&none, |document| {
            assert!(!document.has_attachments().expect("check"));
        });

        let later = [
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 3 0 R (b.txt) 4 0 R] >> >> >>".to_owned(),
            pages(),
            "null".to_owned(),
            "<< /Type /Filespec /F (b.txt) >>".to_owned(),
        ];
        with_document(&later, |document| {
            assert!(document.has_attachments().expect("check"));
        });
    }

    #[test]
    fn stops_at_first_file_spec() {
        // The second entry is malformed; the early-exit check never reaches it.
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 3 0 R (b.txt) << /F (b.txt) >>] >> >> >>".to_owned(),
            pages(),
            "<< /Type /Filespec /F (a.txt) >>".to_owned(),
        ];
        with_document(&objects, |document| {
            assert!(document.has_attachments().expect("check"));
            assert!(document.embedded_files().is_err());
        });
    }

    #[test]
    fn malformed_trees_match_embedded_files_errors() {
        let cases = [
            [
                "<< /Type /Catalog /Pages 2 0 R /Names 5 >>".to_owned(),
                pages(),
            ],
            [
                "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 5 >> >>".to_owned(),
                pages(),
            ],
            [
                "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) << /F (a.txt) >>] >> >> >>".to_owned(),
                pages(),
            ],
        ];
        for objects in &cases {
            with_document(objects, |document| {
                assert_eq!(
                    document.has_attachments(),
                    document.embedded_files().map(|files| !files.is_empty())
                );
                assert!(document.has_attachments().is_err());
            });
        }
    }

    #[test]
    fn deep_tree_is_refused() {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 3 0 R >> >>".to_owned(),
            pages(),
        ];
        for number in 3..68 {
            objects.push(format!("<< /Kids [{} 0 R] >>", number + 1));
        }
        objects.push("<< /Kids [] >>".to_owned());
        with_document(&objects, |document| {
            assert!(matches!(
                document.has_attachments(),
                Err(Error::Malformed {
                    what: "a name tree is nested too deeply",
                    ..
                })
            ));
        });
    }

    #[test]
    fn shared_kids_are_capped() {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 3 0 R >> >>".to_owned(),
            pages(),
        ];
        for number in 3..19 {
            objects.push(format!(
                "<< /Kids [{} 0 R {} 0 R] >>",
                number + 1,
                number + 1
            ));
        }
        objects.push("<< /Kids [] >>".to_owned());
        with_document(&objects, |document| {
            assert_eq!(
                document.has_attachments(),
                document.embedded_files().map(|files| !files.is_empty())
            );
            assert!(matches!(
                document.has_attachments(),
                Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                })
            ));
        });
    }
}
