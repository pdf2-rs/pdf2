//! Embedded files and page associated files authored on [`DocumentBuilder`]
//! (§7.11, §14.13).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};

/// Ceiling on embedded files and page `/AF` entries, matching the reader.
const MAX_ATTACHMENTS: usize = 4096;

fn pdf_text(text: &str) -> Result<Object> {
    caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn validate_name(name: &str) -> Result<()> {
    caps::check_text(name)?;
    if name.is_empty() {
        return Err(Error::malformed("an attachment name must not be empty"));
    }
    if name == "." || name == ".." || name.contains(['/', '\\', '\0']) {
        return Err(Error::malformed(
            "an attachment name must not be a directory or contain a path separator",
        ));
    }
    Ok(())
}

fn validate_description(description: Option<&str>) -> Result<()> {
    if let Some(text) = description {
        caps::check_text(text)?;
    }
    Ok(())
}

fn validate_relationship(relationship: Option<&str>) -> Result<()> {
    if let Some(name) = relationship {
        if name.is_empty() {
            return Err(Error::malformed(
                "an /AFRelationship name must not be empty",
            ));
        }
        caps::check_text(name)?;
    }
    Ok(())
}

fn filespec_name(spec: &Dictionary) -> Option<String> {
    for key in [b"UF".as_slice(), b"F".as_slice()] {
        if let Some(Object::String(text)) = spec.get(key) {
            return Some(text.text_value());
        }
    }
    None
}

impl super::DocumentBuilder {
    fn embedded_entries(&self) -> Result<Vec<(String, ObjectId)>> {
        let Some(Object::Dictionary(catalog)) = self.objects.get(&self.catalog) else {
            return Err(Error::malformed("the catalog object is not a dictionary"));
        };
        let names = match catalog.get(b"Names") {
            None | Some(Object::Null) => return Ok(Vec::new()),
            Some(Object::Dictionary(dict)) => dict,
            Some(_) => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        let tree = match names.get(b"EmbeddedFiles") {
            None | Some(Object::Null) => return Ok(Vec::new()),
            Some(Object::Dictionary(dict)) => dict,
            Some(_) => {
                return Err(Error::malformed(
                    "the /EmbeddedFiles name tree is not a dictionary",
                ));
            }
        };
        let items = match tree.get(b"Names") {
            None => return Ok(Vec::new()),
            Some(Object::Array(items)) => items,
            Some(_) => return Err(Error::malformed("/EmbeddedFiles /Names is not an array")),
        };
        if !items.len().is_multiple_of(2) {
            return Err(Error::malformed(
                "an /EmbeddedFiles /Names array has an unmatched key",
            ));
        }
        let pairs = items.len() / 2;
        if pairs > MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "an /EmbeddedFiles name tree's entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        let mut entries = Vec::with_capacity(pairs);
        for pair in items.chunks(2) {
            let [key, value] = pair else { continue };
            let Object::String(key) = key else {
                return Err(Error::malformed(
                    "an /EmbeddedFiles name-tree key is not a string",
                ));
            };
            let Object::Reference(id) = value else {
                return Err(Error::malformed(
                    "an /EmbeddedFiles value is not an indirect object",
                ));
            };
            entries.push((key.text_value(), *id));
        }
        Ok(entries)
    }

    fn write_embedded_entries(&mut self, entries: &[(String, ObjectId)]) -> Result<()> {
        let mut sorted = entries.to_vec();
        sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
        let mut pairs = Vec::with_capacity(sorted.len() * 2);
        for (key, id) in sorted {
            pairs.push(pdf_text(&key)?);
            pairs.push(Object::reference(id));
        }
        let mut tree = Dictionary::new();
        tree.insert("Names", Object::Array(pairs));
        let catalog = self.catalog_dictionary_mut()?;
        let mut names = match catalog.get(b"Names") {
            None | Some(Object::Null) => Dictionary::new(),
            Some(Object::Dictionary(dict)) => dict.clone(),
            Some(_) => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        names.insert("EmbeddedFiles", Object::Dictionary(tree));
        catalog.insert("Names", Object::Dictionary(names));
        Ok(())
    }

    fn add_attachment_spec(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        relationship: Option<&str>,
    ) -> Result<ObjectId> {
        validate_name(name)?;
        validate_description(description)?;
        validate_relationship(relationship)?;
        let mut entries = self.embedded_entries()?;
        if entries.len() >= MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "an /EmbeddedFiles name tree's entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        if entries.iter().any(|(existing, _)| existing == name) {
            return Err(Error::malformed(
                "an attachment with that name already exists",
            ));
        }
        let mut stream_dict = Dictionary::new();
        stream_dict.insert("Type", Object::name("EmbeddedFile"));
        let stream = self.add_object(Object::Stream(Stream::new(stream_dict, data.to_vec())));
        let stream_id = ObjectId::new(stream, 0);
        let mut spec = Dictionary::new();
        spec.insert("Type", Object::name("Filespec"));
        spec.insert("F", pdf_text(name)?);
        spec.insert("UF", pdf_text(name)?);
        if let Some(text) = description {
            spec.insert("Desc", pdf_text(text)?);
        }
        if let Some(relationship) = relationship {
            spec.insert("AFRelationship", Object::name(relationship));
        }
        let mut ef = Dictionary::new();
        ef.insert("F", Object::reference(stream_id));
        spec.insert("EF", Object::Dictionary(ef));
        let spec_number = self.add_object(Object::Dictionary(spec));
        let spec_id = ObjectId::new(spec_number, 0);
        entries.push((String::from(name), spec_id));
        self.write_embedded_entries(&entries)?;
        Ok(spec_id)
    }

    fn page_object_id(&self, index: usize) -> Result<ObjectId> {
        self.page_object_ids()?
            .get(index)
            .copied()
            .ok_or_else(|| Error::malformed("page index is past the last page"))
    }

    fn page_af_items(&self, page_id: ObjectId) -> Result<Vec<Object>> {
        let Some(Object::Dictionary(page)) = self.objects.get(&page_id.number) else {
            return Err(Error::malformed("the page object is not a dictionary"));
        };
        let items = match page.get(b"AF") {
            None | Some(Object::Null) => Vec::new(),
            Some(Object::Array(items)) => items.clone(),
            Some(_) => return Err(Error::malformed("/AF must be an array")),
        };
        if items.len() > MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        Ok(items)
    }

    fn check_page_af_name(&self, items: &[Object], name: &str) -> Result<()> {
        self.check_af_name(items, name, "the page")
    }

    fn check_af_name(&self, items: &[Object], name: &str, location: &str) -> Result<()> {
        for item in items {
            let Object::Reference(id) = item else {
                return Err(Error::malformed(
                    "an /AF entry must be a file specification dictionary",
                ));
            };
            let Some(Object::Dictionary(spec)) = self.objects.get(&id.number) else {
                return Err(Error::malformed(
                    "an /AF entry must be a file specification dictionary",
                ));
            };
            if filespec_name(spec).as_deref() == Some(name) {
                return Err(Error::malformed(if location == "the catalog" {
                    "an associated file with that name already exists on the catalog"
                } else {
                    "an associated file with that name already exists on the page"
                }));
            }
        }
        Ok(())
    }

    fn catalog_af_items(&self) -> Result<Vec<Object>> {
        let Some(Object::Dictionary(catalog)) = self.objects.get(&self.catalog) else {
            return Err(Error::malformed("the catalog object is not a dictionary"));
        };
        let items = match catalog.get(b"AF") {
            None | Some(Object::Null) => Vec::new(),
            Some(Object::Array(items)) => items.clone(),
            Some(_) => return Err(Error::malformed("/AF must be an array")),
        };
        if items.len() > MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        Ok(items)
    }

    /// Embed `data` in the catalog's `/Names /EmbeddedFiles` tree (§7.11).
    ///
    /// The `/Filespec` carries `/F` and `/UF` set to `name`, `/EF /F` pointing
    /// at an `/EmbeddedFile` stream holding `data`, and `/Desc` when
    /// `description` is given. Names are validated and kept unique; the tree
    /// is written as one sorted `/Names` array. Refusals leave the builder
    /// unchanged.
    pub fn attach_file(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
    ) -> Result<()> {
        self.add_attachment_spec(name, data, description, None)?;
        Ok(())
    }

    /// Embed `data` with an `/AFRelationship` name (§7.11, §14.13).
    ///
    /// Like [`crate::writer::DocumentBuilder::attach_file`], and writes `relationship` to the
    /// `/Filespec`'s `/AFRelationship` entry when present.
    pub fn attach_file_with_relationship(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        relationship: Option<&str>,
    ) -> Result<()> {
        self.add_attachment_spec(name, data, description, relationship)?;
        Ok(())
    }

    /// Embed `data` and associate it with page `page_index` through `/AF`
    /// (§14.13).
    ///
    /// The file is also added to `/Names /EmbeddedFiles`, so both
    /// `embedded_files` and `associated_files` see it. A missing page, a
    /// duplicate name in the tree or on the page, a malformed `/AF` and the
    /// 4096-entry caps are refused before the builder changes.
    pub fn attach_file_to_page(
        &mut self,
        page_index: usize,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        relationship: Option<&str>,
    ) -> Result<()> {
        validate_name(name)?;
        validate_description(description)?;
        validate_relationship(relationship)?;
        let page_id = self.page_object_id(page_index)?;
        let items = self.page_af_items(page_id)?;
        if items.len() >= MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        self.check_page_af_name(&items, name)?;
        let spec_id = self.add_attachment_spec(name, data, description, relationship)?;
        let mut items = self.page_af_items(page_id)?;
        items.push(Object::reference(spec_id));
        let Some(Object::Dictionary(page)) = self.objects.get_mut(&page_id.number) else {
            return Err(Error::malformed("the page object is not a dictionary"));
        };
        page.insert("AF", Object::Array(items));
        Ok(())
    }

    /// Embed `data` and associate it with the document catalog through `/AF`
    /// (§14.13).
    ///
    /// The file is also added to `/Names /EmbeddedFiles`, so both
    /// `embedded_files` and `associated_files` see it with a `None` page
    /// index. A duplicate name in the tree or on the catalog, a malformed
    /// `/AF` and the 4096-entry caps are refused before the builder changes.
    pub fn attach_file_to_document(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        relationship: Option<&str>,
    ) -> Result<()> {
        validate_name(name)?;
        validate_description(description)?;
        validate_relationship(relationship)?;
        let items = self.catalog_af_items()?;
        if items.len() >= MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        self.check_af_name(&items, name, "the catalog")?;
        let spec_id = self.add_attachment_spec(name, data, description, relationship)?;
        let mut items = self.catalog_af_items()?;
        items.push(Object::reference(spec_id));
        let Some(Object::Dictionary(catalog)) = self.objects.get_mut(&self.catalog) else {
            return Err(Error::malformed("the catalog object is not a dictionary"));
        };
        catalog.insert("AF", Object::Array(items));
        Ok(())
    }
}
