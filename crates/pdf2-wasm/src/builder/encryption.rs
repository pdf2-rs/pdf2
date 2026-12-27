//! Encryption on save for [`PdfBuilder`]: the wasm wrapper around
//! [`pdf2::DocumentBuilder::encrypt`].

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::PdfBuilder;

/// Decode a password supplied as a string, a `Uint8Array`, or omitted/`null`.
fn password_bytes(value: &JsValue, name: &str) -> Result<Vec<u8>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(Vec::new());
    }
    if let Some(text) = value.as_string() {
        return Ok(text.into_bytes());
    }
    if let Ok(bytes) = value.clone().dyn_into::<js_sys::Uint8Array>() {
        return Ok(bytes.to_vec());
    }
    Err(JsError::new(&format!(
        "`{name}` must be a string or a Uint8Array"
    )))
}

/// Decode the signed 32-bit `/P` permission word.
fn permission_bits(value: &JsValue) -> Result<i64, JsError> {
    let number = value
        .as_f64()
        .filter(|value| value.is_finite() && value.fract() == 0.0)
        .filter(|value| *value >= i32::MIN as f64 && *value <= i32::MAX as f64)
        .ok_or_else(|| JsError::new("`permissions` must be a signed 32-bit integer"))?;
    Ok(number as i64)
}

#[wasm_bindgen]
impl PdfBuilder {
    /// Encrypt the saved document with the standard security handler.
    ///
    /// [`PdfBuilder::save`] then writes a PDF 2.0 file with `/V 5 /R 6`
    /// AES-256: every string and stream, including the XMP metadata and the
    /// object stream, is encrypted, and `/P` stores `permissions`. Open the
    /// result with either the user or owner password; an empty user password
    /// (the default when `userPassword` is `''`, `null` or omitted) lets the
    /// file open without a password, as the standard specifies. Passwords
    /// longer than 127 bytes are truncated to their first 127 bytes per
    /// revision 6.
    ///
    /// `userPassword` and `ownerPassword` are strings or `Uint8Array`s
    /// (encoded as UTF-8 bytes for strings); `permissions` is the signed
    /// 32-bit `/P` bit mask (`4` print, `8` modify, `16` copy, `32`
    /// annotate, `256` fill forms, `512` accessibility, `1024` assemble,
    /// `2048` high-quality print). Saving the same document with the same
    /// passwords and permissions is byte-identical, as the core
    /// [`pdf2::DocumentBuilder::encrypt`] documents.
    ///
    /// Throws a JavaScript error, leaving the builder unchanged, when a
    /// password is not a string, `Uint8Array`, `null` or `undefined`, or when
    /// `permissions` is not a finite integer in the signed 32-bit range.
    #[wasm_bindgen(js_name = encrypt)]
    pub fn encrypt(
        &mut self,
        user_password: JsValue,
        owner_password: JsValue,
        permissions: JsValue,
    ) -> Result<(), JsError> {
        let user = password_bytes(&user_password, "userPassword")?;
        let owner = password_bytes(&owner_password, "ownerPassword")?;
        let permissions = permission_bits(&permissions)?;
        self.builder.encrypt(&user, &owner, permissions);
        Ok(())
    }
}
