//! JSON for `pdf2 info --json`'s `"encryption"` field.

use pdf2::EncryptionInfo;

use crate::json;

/// Render encryption-handler details as a JSON object, or `null` when plain.
pub(crate) fn encryption_json(info: Option<&EncryptionInfo>) -> String {
    let Some(info) = info else {
        return "null".to_owned();
    };
    let filters = info
        .crypt_filters
        .iter()
        .map(|(name, cipher)| format!("{}:{}", json::string(name), json::string(cipher)))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"version\":{},\"revision\":{},\"keyLength\":{},\"encryptMetadata\":{},\"stringCipher\":{},\"streamCipher\":{},\"embeddedCipher\":{},\"cryptFilters\":{{{filters}}}}}",
        info.version,
        info.revision,
        info.key_length,
        info.encrypt_metadata,
        json::string(&info.string_cipher),
        json::string(&info.stream_cipher),
        json::string(&info.embedded_cipher),
    )
}
