//! JSON for `pdf2 info --json`'s `"catalogPermissions"` field.

use pdf2::{CatalogPermissions, Object, ObjectId};

use crate::json;

fn object_text(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn entry_json(value: Option<&Object>) -> String {
    match value {
        None => "null".to_owned(),
        Some(Object::Reference(id)) => {
            format!("{{\"reference\":{}}}", json::string(&object_text(*id)))
        }
        Some(other) => format!("{{\"dictionary\":{}}}", json::string(&other.to_string())),
    }
}

/// Render the catalog `/Perms` entries as a JSON object, or `null` when absent.
///
/// Each entry is an object naming how the raw value was written: a
/// `{"reference":"n g"}` for an indirect reference or a
/// `{"dictionary":"<< ... >>"}` for a direct dictionary.
pub(crate) fn catalog_permissions_json(perms: Option<&CatalogPermissions>) -> String {
    let Some(perms) = perms else {
        return "null".to_owned();
    };
    format!(
        "{{\"docMdp\":{},\"usageRights\":{},\"usageRightsPdf15\":{},\"certification\":{}}}",
        entry_json(perms.doc_mdp.as_ref()),
        entry_json(perms.usage_rights.as_ref()),
        entry_json(perms.usage_rights_pdf15.as_ref()),
        entry_json(perms.certification.as_ref()),
    )
}
