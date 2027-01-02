//! CLI formatting and authoring helpers for `/Info` extras (§14.3.3):
//! `/Trapped` and custom string entries.

use pdf2::{InfoExtras, InfoTrapped, MutableDocument};

/// JSON value for `/Trapped`: a string or `null`.
pub(crate) fn trapped_json(extras: Option<&InfoExtras>) -> String {
    match extras.and_then(|extras| extras.trapped) {
        Some(trapped) => crate::json::string(trapped.as_str()),
        None => "null".to_owned(),
    }
}

/// JSON object of custom `/Info` string entries.
pub(crate) fn entries_json(extras: Option<&InfoExtras>) -> String {
    let mut out = String::from("{");
    if let Some(extras) = extras {
        for (index, (key, value)) in extras.entries.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&crate::json::string(key));
            out.push(':');
            out.push_str(&crate::json::string(value));
        }
    }
    out.push('}');
    out
}

/// Print `/Trapped` and custom entries as text lines after the standard fields.
pub(crate) fn print_text(extras: Option<&InfoExtras>) {
    let Some(extras) = extras else {
        return;
    };
    if let Some(trapped) = extras.trapped {
        println!("info trapped: {}", crate::term::safe(trapped.as_str()));
    }
    for (key, value) in &extras.entries {
        println!(
            "info custom {}: {}",
            crate::term::safe(key),
            crate::term::safe(value)
        );
    }
}

/// Apply `--trapped`, `--info-entry` and `--remove-info-entry` to an edit.
pub(crate) fn apply_set_info_extras(
    edit: &mut MutableDocument,
    trapped: Option<InfoTrapped>,
    entries: &[(String, Option<String>)],
) -> pdf2::Result<()> {
    if let Some(trapped) = trapped {
        edit.set_info_trapped(Some(trapped))?;
    }
    for (name, value) in entries {
        edit.set_info_entry(name, value.as_deref())?;
    }
    Ok(())
}
