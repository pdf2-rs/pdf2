//! PDF 2.0 viewer preferences clause (ISO 32000-2 §12.2, Table 150).
//!
//! The catalog's `/ViewerPreferences` dictionary, when present, holds
//! enumerated name entries (`/Direction`, `/PrintScaling`, `/Duplex`,
//! `/NonFullScreenPageMode`, `/ViewArea`, `/ViewClip`, `/PrintArea`,
//! `/PrintClip`), boolean flags, a positive `/NumCopies` integer and the
//! `/PrintPageRange` and `/Enforce` arrays. Each value is compared with the
//! values the standard permits, and array scans are bounded.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use super::resolve;
use crate::validate::Finding;

const CHECK: &str = "pdf2-viewer-preferences";
const CLAUSE: &str = "12.2";
const MAX_RANGE_PAIRS: usize = 4096;
const MAX_ENFORCE_ENTRIES: usize = 4096;

const DIRECTION: [&[u8]; 2] = [b"L2R", b"R2L"];
const PRINT_SCALING: [&[u8]; 2] = [b"None", b"AppDefault"];
const DUPLEX: [&[u8]; 3] = [b"Simplex", b"DuplexFlipShortEdge", b"DuplexFlipLongEdge"];
const NON_FULL_SCREEN: [&[u8]; 4] = [b"UseNone", b"UseOutlines", b"UseThumbs", b"UseOC"];
const BOUNDARIES: [&[u8]; 5] = [b"MediaBox", b"CropBox", b"BleedBox", b"TrimBox", b"ArtBox"];
const BOUNDARY_KEYS: [&[u8]; 4] = [b"ViewArea", b"ViewClip", b"PrintArea", b"PrintClip"];
const BOOLEAN_KEYS: [&[u8]; 7] = [
    b"HideToolbar",
    b"HideMenubar",
    b"HideWindowUI",
    b"FitWindow",
    b"CenterWindow",
    b"DisplayDocTitle",
    b"PickTrayByPDFSize",
];
const ENFORCE_KEYS: [&[u8]; 13] = [
    b"HideToolbar",
    b"HideMenubar",
    b"HideWindowUI",
    b"FitWindow",
    b"CenterWindow",
    b"DisplayDocTitle",
    b"NonFullScreenPageMode",
    b"Direction",
    b"PrintScaling",
    b"Duplex",
    b"PickTrayByPDFSize",
    b"PrintPageRange",
    b"NumCopies",
];

fn push(findings: &mut Vec<Finding>, detail: String) {
    findings.push(Finding {
        check: CHECK,
        clause: CLAUSE,
        detail,
    });
}

fn check_enum(
    document: &Document,
    preferences: &Dictionary,
    key: &[u8],
    allowed: &[&[u8]],
    findings: &mut Vec<Finding>,
) {
    let Some(raw) = preferences.get(key) else {
        return;
    };
    let spelled = String::from_utf8_lossy(key);
    match resolve(document, raw) {
        Some(Object::Null) => {}
        Some(Object::Name(name)) if allowed.contains(&name.as_slice()) => {}
        Some(Object::Name(name)) => push(
            findings,
            format!(
                "/ViewerPreferences /{spelled} is /{}; it is not a standard value",
                String::from_utf8_lossy(&name)
            ),
        ),
        Some(_) => push(
            findings,
            format!("/ViewerPreferences /{spelled} is not a name"),
        ),
        None => push(
            findings,
            format!("/ViewerPreferences /{spelled} does not resolve"),
        ),
    }
}

fn check_boolean(
    document: &Document,
    preferences: &Dictionary,
    key: &[u8],
    findings: &mut Vec<Finding>,
) {
    let Some(raw) = preferences.get(key) else {
        return;
    };
    let spelled = String::from_utf8_lossy(key);
    match resolve(document, raw) {
        Some(Object::Null | Object::Boolean(_)) => {}
        Some(_) => push(
            findings,
            format!("/ViewerPreferences /{spelled} is not a boolean"),
        ),
        None => push(
            findings,
            format!("/ViewerPreferences /{spelled} does not resolve"),
        ),
    }
}

fn check_num_copies(document: &Document, preferences: &Dictionary, findings: &mut Vec<Finding>) {
    let Some(raw) = preferences.get(b"NumCopies") else {
        return;
    };
    match resolve(document, raw) {
        Some(Object::Null) => {}
        Some(Object::Integer(copies)) if copies >= 1 => {}
        Some(Object::Integer(copies)) => push(
            findings,
            format!("/ViewerPreferences /NumCopies is {copies}; it must be at least 1"),
        ),
        Some(_) => push(
            findings,
            "/ViewerPreferences /NumCopies is not an integer".to_owned(),
        ),
        None => push(
            findings,
            "/ViewerPreferences /NumCopies does not resolve".to_owned(),
        ),
    }
}

fn check_print_page_range(
    document: &Document,
    preferences: &Dictionary,
    findings: &mut Vec<Finding>,
) {
    let Some(raw) = preferences.get(b"PrintPageRange") else {
        return;
    };
    let resolved = match resolve(document, raw) {
        Some(Object::Null) => return,
        Some(object) => object,
        None => {
            push(
                findings,
                "/ViewerPreferences /PrintPageRange does not resolve".to_owned(),
            );
            return;
        }
    };
    let Object::Array(items) = resolved else {
        push(
            findings,
            "/ViewerPreferences /PrintPageRange is not an array".to_owned(),
        );
        return;
    };
    if !items.len().is_multiple_of(2) {
        push(
            findings,
            format!(
                "/ViewerPreferences /PrintPageRange has {} entries; it must hold page-number pairs",
                items.len()
            ),
        );
        return;
    }
    let pairs = items.len() / 2;
    if pairs > MAX_RANGE_PAIRS {
        push(
            findings,
            format!(
                "/ViewerPreferences /PrintPageRange has {pairs} pairs; checking only the first {MAX_RANGE_PAIRS}"
            ),
        );
    }
    let mut previous_end: Option<i64> = None;
    for (pair_index, pair) in items
        .as_chunks::<2>()
        .0
        .iter()
        .take(MAX_RANGE_PAIRS)
        .enumerate()
    {
        let first = resolve(document, &pair[0]).and_then(|object| object.as_integer());
        let last = resolve(document, &pair[1]).and_then(|object| object.as_integer());
        let (Some(first), Some(last)) = (first, last) else {
            push(
                findings,
                format!(
                    "/ViewerPreferences /PrintPageRange pair {pair_index} is not a pair of integers"
                ),
            );
            continue;
        };
        if first < 0 || last < 0 {
            push(
                findings,
                format!(
                    "/ViewerPreferences /PrintPageRange pair {pair_index} has a negative page number"
                ),
            );
        }
        if first > last {
            push(
                findings,
                format!(
                    "/ViewerPreferences /PrintPageRange pair {pair_index} is [{first}, {last}]; the pair must be in ascending order"
                ),
            );
        }
        if let Some(end) = previous_end
            && first <= end
        {
            push(
                findings,
                format!(
                    "/ViewerPreferences /PrintPageRange pair {pair_index} starts at {first}, which does not follow the preceding range ending at {end}"
                ),
            );
        }
        previous_end = Some(last);
    }
}

fn check_enforce(document: &Document, preferences: &Dictionary, findings: &mut Vec<Finding>) {
    let Some(raw) = preferences.get(b"Enforce") else {
        return;
    };
    let resolved = match resolve(document, raw) {
        Some(Object::Null) => return,
        Some(object) => object,
        None => {
            push(
                findings,
                "/ViewerPreferences /Enforce does not resolve".to_owned(),
            );
            return;
        }
    };
    let Object::Array(items) = resolved else {
        push(
            findings,
            "/ViewerPreferences /Enforce is not an array".to_owned(),
        );
        return;
    };
    if items.len() > MAX_ENFORCE_ENTRIES {
        push(
            findings,
            format!(
                "/ViewerPreferences /Enforce has {} entries; checking only the first {MAX_ENFORCE_ENTRIES}",
                items.len()
            ),
        );
    }
    let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
    for (index, item) in items.iter().take(MAX_ENFORCE_ENTRIES).enumerate() {
        let Some(name) =
            resolve(document, item).and_then(|object| object.as_name().map(|name| name.to_vec()))
        else {
            push(
                findings,
                format!("/ViewerPreferences /Enforce entry {index} is not a name"),
            );
            continue;
        };
        if !ENFORCE_KEYS.contains(&name.as_slice()) {
            push(
                findings,
                format!(
                    "/ViewerPreferences /Enforce entry {index} is /{}, which is not an enforceable preference",
                    String::from_utf8_lossy(&name)
                ),
            );
            continue;
        }
        if !seen.insert(name.clone()) {
            push(
                findings,
                format!(
                    "/ViewerPreferences /Enforce repeats /{}",
                    String::from_utf8_lossy(&name)
                ),
            );
        }
    }
}

/// Run the viewer preferences clause.
pub(crate) fn viewer_preferences_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(raw) = catalog.get(b"ViewerPreferences") else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let resolved = match resolve(document, raw) {
        Some(Object::Null) => return findings,
        Some(object) => object,
        None => {
            push(
                &mut findings,
                "catalog /ViewerPreferences does not resolve".to_owned(),
            );
            return findings;
        }
    };
    let Object::Dictionary(preferences) = resolved else {
        push(
            &mut findings,
            "catalog /ViewerPreferences is not a dictionary".to_owned(),
        );
        return findings;
    };
    check_enum(
        document,
        &preferences,
        b"Direction",
        &DIRECTION,
        &mut findings,
    );
    check_enum(
        document,
        &preferences,
        b"PrintScaling",
        &PRINT_SCALING,
        &mut findings,
    );
    check_enum(document, &preferences, b"Duplex", &DUPLEX, &mut findings);
    check_enum(
        document,
        &preferences,
        b"NonFullScreenPageMode",
        &NON_FULL_SCREEN,
        &mut findings,
    );
    for key in BOUNDARY_KEYS {
        check_enum(document, &preferences, key, &BOUNDARIES, &mut findings);
    }
    for key in BOOLEAN_KEYS {
        check_boolean(document, &preferences, key, &mut findings);
    }
    check_num_copies(document, &preferences, &mut findings);
    check_print_page_range(document, &preferences, &mut findings);
    check_enforce(document, &preferences, &mut findings);
    findings
}
