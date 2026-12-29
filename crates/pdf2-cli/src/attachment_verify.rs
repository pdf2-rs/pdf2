//! `attachments --verify`: compare embedded-file `/Params` with decoded bytes.

use pdf2::Document;

use crate::args::{Failure, Run};
use crate::commands::{at, display, hex, yes_no};
use crate::json;

fn optional_integer(value: Option<i64>) -> String {
    value.map_or_else(|| "null".to_owned(), |number| number.to_string())
}

fn optional_bool(value: Option<bool>) -> String {
    value.map_or_else(|| "null".to_owned(), |flag| flag.to_string())
}

fn optional_hex(value: Option<&[u8]>) -> String {
    match value {
        Some(bytes) => json::string(&hex(bytes)),
        None => "null".to_owned(),
    }
}

pub(crate) fn verify(run: &Run, document: &Document, name: &str) -> Result<(), Failure> {
    let Some(integrity) = document
        .verify_attachment(name)
        .map_err(|error| at(run, error))?
    else {
        return Err(Failure::input(format!(
            "{}: no attachment named `{name}`",
            display(run)
        )));
    };
    if run.json {
        println!(
            "{{\"file\":{},\"name\":{},\"size\":{},\"computedSize\":{},\"sizeMatches\":{},\"checksum\":{},\"computedChecksum\":{},\"checksumMatches\":{}}}",
            json::string(&display(run)),
            json::string(name),
            optional_integer(integrity.size),
            integrity.computed_size,
            optional_bool(integrity.size_matches),
            optional_hex(integrity.checksum.as_deref()),
            json::string(&hex(&integrity.computed_checksum)),
            optional_bool(integrity.checksum_matches),
        );
    } else {
        println!("name: {name}");
        match integrity.size {
            Some(size) => println!(
                "size: {size} (computed {}, matches: {})",
                integrity.computed_size,
                yes_no(integrity.size_matches == Some(true))
            ),
            None => println!("size: none (computed {})", integrity.computed_size),
        }
        match &integrity.checksum {
            Some(checksum) => println!(
                "checksum: {} (computed {}, matches: {})",
                hex(checksum),
                hex(&integrity.computed_checksum),
                yes_no(integrity.checksum_matches == Some(true))
            ),
            None => println!(
                "checksum: none (computed {})",
                hex(&integrity.computed_checksum)
            ),
        }
    }
    Ok(())
}
