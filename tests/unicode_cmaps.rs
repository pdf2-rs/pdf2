//! Unicode predefined CMaps (GB/CNS/Korea) extract text without /ToUnicode.
#![cfg(any(feature = "gbk-core", feature = "cns", feature = "korean"))]

#[path = "cmap_support/mod.rs"]
mod support;
use support::{extract, type0_with};

#[cfg(feature = "gbk-core")]
#[test]
fn unigb_ucs2_h_extracts_chinese() {
    assert_eq!(extract(&type0_with("UniGB-UCS2-H", "GB1", "4E 2D")), "中");
}

#[cfg(feature = "cns")]
#[test]
fn unicns_ucs2_h_extracts_chinese() {
    assert_eq!(extract(&type0_with("UniCNS-UCS2-H", "CNS1", "4E 2D")), "中");
}

#[cfg(feature = "korean")]
#[test]
fn uniks_ucs2_h_extracts_korean() {
    assert_eq!(
        extract(&type0_with("UniKS-UCS2-H", "Korea1", "D5 5C")),
        "한"
    );
}
