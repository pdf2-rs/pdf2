//! Pure clause tables for PDF/A action and annotation validation.

pub(crate) fn forbidden_action(part: &[u8], action: &[u8]) -> bool {
    let common: &[&[u8]] = &[
        b"Launch",
        b"Sound",
        b"Movie",
        b"ResetForm",
        b"ImportData",
        b"Hide",
        b"Rendition",
        b"Trans",
        b"SetOCGState",
        b"GoTo3DView",
        b"SetState",
        b"NOP",
    ];
    if common.contains(&action) {
        return true;
    }
    if part == b"4" {
        false
    } else {
        action == b"JavaScript"
    }
}

pub(crate) fn named_action_ok(name: &[u8]) -> bool {
    matches!(name, b"NextPage" | b"PrevPage" | b"FirstPage" | b"LastPage")
}

pub(crate) fn annotation_type_allowed(part: &[u8], subtype: &[u8]) -> bool {
    const BASE: &[&[u8]] = &[
        b"Text",
        b"Link",
        b"FreeText",
        b"Line",
        b"Square",
        b"Circle",
        b"Polygon",
        b"PolyLine",
        b"Highlight",
        b"Underline",
        b"Squiggly",
        b"StrikeOut",
        b"Stamp",
        b"Caret",
        b"Ink",
        b"Popup",
        b"Widget",
        b"PrinterMark",
        b"TrapNet",
        b"Watermark",
    ];
    if BASE.contains(&subtype) {
        return true;
    }
    match part {
        b"1" => subtype == b"Screen",
        b"4" => matches!(subtype, b"Redact" | b"Projection"),
        _ => matches!(subtype, b"FileAttachment"),
    }
}
