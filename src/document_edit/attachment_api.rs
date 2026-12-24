//! Public `MutableDocument` attachment authoring methods (§7.11, §14.13).

use super::attachment_edit::{
    MAX_ATTACHMENTS, af_array, af_entry_name, attach_entry, catalog_state, embedded_entries,
    new_stream, remove_page_af, resolve_top, set_text_entry, validate_description, validate_name,
    validate_relationship, write_af, written_tree,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use alloc::vec::Vec;

impl MutableDocument {
    /// Add an embedded file to the catalog's `/Names /EmbeddedFiles` tree
    /// (§7.11) through the incremental overlay.
    ///
    /// Refuses an empty or directory-like name, a name past the text cap, a
    /// duplicate name, a malformed name tree and a document whose `/Names` or
    /// `/EmbeddedFiles` entry is not a dictionary. Existing attachments are
    /// preserved in a sorted flat `/Names` array. The `/Filespec` carries `/F`
    /// and `/UF` set to `name`, `/EF /F` pointing at the data stream, and
    /// `/Desc` when `description` is given.
    pub fn attach_file(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
    ) -> Result<()> {
        attach_entry(self, name, data, description, None)?;
        Ok(())
    }

    /// Add an embedded file with an `/AFRelationship` name (§7.11, §14.13).
    ///
    /// Like [`MutableDocument::attach_file`], and writes `relationship` to the
    /// `/Filespec`'s `/AFRelationship` entry when present.
    pub fn attach_file_with_relationship(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        relationship: Option<&str>,
    ) -> Result<()> {
        attach_entry(self, name, data, description, relationship)?;
        Ok(())
    }

    /// Attach a new embedded file and associate it with page `page_index`
    /// through the page's `/AF` array (§14.13).
    ///
    /// The file is added to the catalog `/Names /EmbeddedFiles` tree as well,
    /// so `embedded_files` and `associated_files` both see it. Refuses a
    /// direct page, an out-of-range page, an `/AF` entry cap, a malformed
    /// `/AF` or name tree, and a name that already exists in either the name
    /// tree or the page's `/AF` array.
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
        let page = self.page(page_index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no /AF array to edit"))?;
        let page_dict = self
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let mut items = af_array(self, &page_dict)?;
        if items.len() >= MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        for item in &items {
            if af_entry_name(self, item)?.as_deref() == Some(name) {
                return Err(Error::malformed(
                    "an associated file with that name already exists on the page",
                ));
            }
        }
        let spec_id = attach_entry(self, name, data, description, relationship)?;
        items.push(Object::Reference(spec_id));
        write_af(self, page_id, page_dict, items);
        Ok(())
    }

    /// Replace an existing attachment's data and metadata in place (§7.11).
    ///
    /// Finds the `/Names /EmbeddedFiles` entry named `name` and rewrites its
    /// `/Filespec`: `/F` and `/UF` become `name`, `/Desc` and
    /// `/AFRelationship` are replaced (removed when `None`), and `/EF /F`
    /// points at a stream holding `data`. No name-tree entry is duplicated, so
    /// existing `/AF` references to the same `/Filespec` see the update too.
    /// Refuses an unknown name or a malformed name tree.
    pub fn update_attachment(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        relationship: Option<&str>,
    ) -> Result<()> {
        validate_name(name)?;
        validate_description(description)?;
        validate_relationship(relationship)?;
        let (_, _, names) = catalog_state(self)?;
        let entries = embedded_entries(self, &names)?;
        let spec_id = entries
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, id)| *id)
            .ok_or_else(|| Error::malformed("no attachment with that name"))?;
        let mut spec = self
            .get_object(spec_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("an attachment /Filespec is not a dictionary"))?;
        let mut ef = match spec.get(b"EF") {
            None => Dictionary::new(),
            Some(value) => match resolve_top(self, value)? {
                Object::Dictionary(dict) => dict,
                Object::Null => Dictionary::new(),
                _ => return Err(Error::malformed("an attachment /EF is not a dictionary")),
            },
        };
        let existing = ef
            .get(b"F")
            .or_else(|| ef.get(b"UF"))
            .and_then(Object::as_reference);
        let stream_id = match existing {
            Some(id) if matches!(self.get_object(id)?, Object::Stream(_)) => {
                let mut dict = Dictionary::new();
                dict.insert("Type", Object::name("EmbeddedFile"));
                self.set_object(id, Object::Stream(Stream::new(dict, data.to_vec())));
                id
            }
            _ => new_stream(self, data)?,
        };
        ef.insert("F", Object::Reference(stream_id));
        if ef.get(b"UF").is_some() {
            ef.insert("UF", Object::Reference(stream_id));
        }
        spec.insert("Type", Object::name("Filespec"));
        set_text_entry(&mut spec, b"F", Some(name));
        set_text_entry(&mut spec, b"UF", Some(name));
        set_text_entry(&mut spec, b"Desc", description);
        match relationship {
            Some(value) => {
                spec.insert("AFRelationship", Object::name(value));
            }
            None => {
                spec.remove(b"AFRelationship");
            }
        }
        spec.insert("EF", Object::Dictionary(ef));
        self.set_object(spec_id, Object::Dictionary(spec));
        Ok(())
    }

    /// Rename an embedded file in the `/Names /EmbeddedFiles` name tree
    /// (§7.11), keeping its data, description and `/AFRelationship`.
    ///
    /// The tree is rewritten sorted with the new key and the `/Filespec`'s
    /// `/F` and `/UF` are updated to `new_name`, so every catalog or page
    /// `/AF` entry referring to that specification sees the new name. Refuses
    /// an empty, directory-like or oversized name, an unknown source name, a
    /// duplicate destination name in the tree or in any `/AF` array, and a
    /// malformed name tree before the overlay changes.
    pub fn rename_attachment(&mut self, name: &str, new_name: &str) -> Result<()> {
        validate_name(name)?;
        validate_name(new_name)?;
        let (root_id, mut catalog, mut names) = catalog_state(self)?;
        let mut entries = embedded_entries(self, &names)?;
        let Some(position) = entries.iter().position(|(existing, _)| existing == name) else {
            return Err(Error::malformed("no attachment with that name"));
        };
        let spec_id = entries[position].1;
        if name == new_name {
            return Ok(());
        }
        if entries.iter().any(|(existing, _)| existing == new_name) {
            return Err(Error::malformed(
                "an attachment with the new name already exists",
            ));
        }
        let mut duplicate = None;
        if catalog.get(b"AF").is_some() {
            for item in af_array(self, &catalog)? {
                let same_spec = item
                    .as_reference()
                    .is_some_and(|id| id.number == spec_id.number);
                if !same_spec && af_entry_name(self, &item)?.as_deref() == Some(new_name) {
                    duplicate = Some(());
                    break;
                }
            }
        }
        if duplicate.is_none() {
            let page_ids: Vec<ObjectId> = self
                .pages()?
                .into_iter()
                .filter_map(|page| page.id)
                .collect();
            for page_id in page_ids {
                let dict = self
                    .get_object(page_id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("a page object is not a dictionary"))?;
                if dict.get(b"AF").is_none() {
                    continue;
                }
                for item in af_array(self, &dict)? {
                    let same_spec = item
                        .as_reference()
                        .is_some_and(|id| id.number == spec_id.number);
                    if !same_spec && af_entry_name(self, &item)?.as_deref() == Some(new_name) {
                        duplicate = Some(());
                        break;
                    }
                }
                if duplicate.is_some() {
                    break;
                }
            }
        }
        if duplicate.is_some() {
            return Err(Error::malformed(
                "an associated file with the new name already exists",
            ));
        }
        entries[position].0 = alloc::string::String::from(new_name);
        let tree = written_tree(&entries);
        names.insert("EmbeddedFiles", tree);
        let mut spec = self
            .get_object(spec_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("an attachment /Filespec is not a dictionary"))?;
        set_text_entry(&mut spec, b"F", Some(new_name));
        set_text_entry(&mut spec, b"UF", Some(new_name));
        self.set_object(spec_id, Object::Dictionary(spec));
        catalog.insert("Names", Object::Dictionary(names));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove an attachment named `name` from the `/Names /EmbeddedFiles` tree
    /// and from every catalog and page `/AF` array (§7.11, §14.13).
    ///
    /// Empty name-tree nodes, an empty `/EmbeddedFiles` entry and a `Names`
    /// dictionary with no keys left are pruned; an empty `/AF` array is
    /// removed. Unrelated `/Names` trees are preserved. Refuses an unknown
    /// name, a malformed tree and a document with no `/Names` or `/AF`.
    pub fn remove_attachment(&mut self, name: &str) -> Result<()> {
        validate_name(name)?;
        let (root_id, mut catalog, mut names) = catalog_state(self)?;
        let mut entries = embedded_entries(self, &names)?;
        let removed: Vec<ObjectId> = entries
            .iter()
            .filter(|(existing, _)| existing == name)
            .map(|(_, id)| *id)
            .collect();
        if !removed.is_empty() {
            entries.retain(|(existing, _)| existing != name);
            if entries.is_empty() {
                names.remove(b"EmbeddedFiles");
            } else {
                names.insert("EmbeddedFiles", written_tree(&entries));
            }
        }
        let tree_changed = !removed.is_empty();
        let mut found = tree_changed;
        let mut catalog_changed = tree_changed;
        if catalog.get(b"AF").is_some() {
            let items = af_array(self, &catalog)?;
            let before = items.len();
            let mut kept = Vec::with_capacity(items.len());
            for item in items {
                let linked = item
                    .as_reference()
                    .is_some_and(|id| removed.iter().any(|gone| gone.number == id.number));
                if linked || af_entry_name(self, &item)?.as_deref() == Some(name) {
                    continue;
                }
                kept.push(item);
            }
            if kept.len() != before {
                found = true;
                catalog_changed = true;
                if kept.is_empty() {
                    catalog.remove(b"AF");
                } else {
                    catalog.insert("AF", Object::Array(kept));
                }
            }
        }
        let page_ids: Vec<ObjectId> = self
            .pages()?
            .into_iter()
            .filter_map(|page| page.id)
            .collect();
        for page_id in page_ids {
            if remove_page_af(self, page_id, name, &removed)? {
                found = true;
            }
        }
        if !found {
            return Err(Error::malformed("no attachment with that name"));
        }
        if tree_changed {
            if names.entries().is_empty() {
                catalog.remove(b"Names");
            } else {
                catalog.insert("Names", Object::Dictionary(names));
            }
        }
        if catalog_changed {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }

    /// Attach a new embedded file and associate it with the document catalog
    /// through the catalog's `/AF` array (§14.13).
    ///
    /// The file is added to the catalog `/Names /EmbeddedFiles` tree as well,
    /// so `embedded_files` and `associated_files` both see it with a `None`
    /// page index. Refuses a duplicate name in the tree or on the catalog, a
    /// malformed `/AF` or name tree, and the 4096-entry caps before the
    /// overlay changes.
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
        let (_root_id, catalog, _names) = catalog_state(self)?;
        let items = af_array(self, &catalog)?;
        if items.len() >= MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        for item in &items {
            if af_entry_name(self, item)?.as_deref() == Some(name) {
                return Err(Error::malformed(
                    "an associated file with that name already exists on the catalog",
                ));
            }
        }
        let spec_id = attach_entry(self, name, data, description, relationship)?;
        let (root_id, catalog, _names) = catalog_state(self)?;
        let mut items = af_array(self, &catalog)?;
        items.push(Object::Reference(spec_id));
        write_af(self, root_id, catalog, items);
        Ok(())
    }

    /// Remove the association between page `page_index` and the file named
    /// `name` from the page's `/AF` array (§14.13).
    ///
    /// The embedded file itself (its `/EmbeddedFiles` entry and stream) stays;
    /// use [`MutableDocument::remove_attachment`] to remove it as well. An
    /// empty `/AF` array is pruned. Refuses a missing page association, a
    /// direct page or a malformed `/AF`.
    pub fn remove_page_attachment(&mut self, page_index: usize, name: &str) -> Result<()> {
        validate_name(name)?;
        let page = self.page(page_index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no /AF array to edit"))?;
        let dict = self
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        if dict.get(b"AF").is_none() {
            return Err(Error::malformed("no page association with that name"));
        }
        let items = af_array(self, &dict)?;
        let before = items.len();
        let mut kept = Vec::with_capacity(items.len());
        for item in items {
            if af_entry_name(self, &item)?.as_deref() == Some(name) {
                continue;
            }
            kept.push(item);
        }
        if kept.len() == before {
            return Err(Error::malformed("no page association with that name"));
        }
        write_af(self, page_id, dict, kept);
        Ok(())
    }
}
