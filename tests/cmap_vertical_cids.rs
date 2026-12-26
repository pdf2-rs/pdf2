//! Literal Adobe H/V CID pairs for every predefined vertical override alias.

use pdf2::{EncodingCMap, PredefinedCMap};

type Case = (&'static str, &'static str, u32, u8, u32, u32);

fn assert_pairs(cases: &[Case]) {
    for &(vertical_name, horizontal_name, code, width, vertical_cid, horizontal_cid) in cases {
        let vertical = PredefinedCMap::by_name(vertical_name.as_bytes())
            .unwrap_or_else(|| panic!("missing {vertical_name}"));
        let horizontal = PredefinedCMap::by_name(horizontal_name.as_bytes())
            .unwrap_or_else(|| panic!("missing {horizontal_name}"));
        assert_eq!(
            vertical.cid(code, width),
            Some(vertical_cid),
            "{vertical_name}: Adobe V CID for {code:04x}"
        );
        assert_eq!(
            horizontal.cid(code, width),
            Some(horizontal_cid),
            "{horizontal_name}: horizontal lookup must ignore V overrides"
        );
    }
}

#[test]
fn japan1_vertical_aliases_use_their_adobe_overrides() {
    assert_pairs(&[
        ("90ms-RKSJ-V", "90ms-RKSJ-H", 0x8141, 2, 7887, 634),
        ("90msp-RKSJ-V", "90msp-RKSJ-H", 0x8141, 2, 7887, 634),
        ("90pv-RKSJ-V", "90pv-RKSJ-H", 0x8141, 2, 7887, 634),
        ("78ms-RKSJ-V", "78ms-RKSJ-H", 0x8141, 2, 7887, 634),
        ("78-RKSJ-V", "78-RKSJ-H", 0x8141, 2, 7887, 634),
        ("78-EUC-V", "78-EUC-H", 0xA1A2, 2, 7887, 634),
        ("78-V", "78-H", 0x2122, 2, 7887, 634),
        ("RKSJ-V", "RKSJ-H", 0x8141, 2, 7887, 634),
        ("EUC-V", "EUC-H", 0xA1A2, 2, 7887, 634),
        ("Add-V", "Add-H", 0x2122, 2, 7887, 634),
        ("Add-RKSJ-V", "Add-RKSJ-H", 0x8141, 2, 7887, 634),
        ("Ext-V", "Ext-H", 0x2122, 2, 7887, 634),
        ("Ext-RKSJ-V", "Ext-RKSJ-H", 0x8141, 2, 7887, 634),
        ("NWP-V", "NWP-H", 0x2122, 2, 7887, 634),
        ("UniJIS-UCS2-V", "UniJIS-UCS2-H", 0x3001, 2, 7887, 634),
    ]);
    let vertical = PredefinedCMap::by_name(b"90ms-RKSJ-V").expect("vertical CMap");
    assert_eq!(vertical.cid(0x20, 1), Some(231), "H fallback");
}

#[cfg(feature = "gbk-core")]
#[test]
fn gb1_core_vertical_aliases_use_their_adobe_overrides() {
    assert_pairs(&[
        ("GBK-EUC-V", "GBK-EUC-H", 0xA1A2, 2, 575, 97),
        ("UniGB-UCS2-V", "UniGB-UCS2-H", 0x3001, 2, 575, 97),
    ]);
}

#[cfg(feature = "gbk")]
#[test]
fn gb1_extended_vertical_aliases_use_their_adobe_overrides() {
    assert_pairs(&[
        ("GBpc-EUC-V", "GBpc-EUC-H", 0xA1A2, 2, 575, 97),
        ("GB-EUC-V", "GB-EUC-H", 0xA1A2, 2, 575, 97),
        ("GBK2K-V", "GBK2K-H", 0xA1A2, 2, 575, 97),
        ("GBT-EUC-V", "GBT-EUC-H", 0xA1A2, 2, 575, 97),
        ("GBKp-EUC-V", "GBKp-EUC-H", 0xA1A2, 2, 575, 97),
        ("GBTpc-EUC-V", "GBTpc-EUC-H", 0xA1A2, 2, 575, 97),
        ("GBT-V", "GBT-H", 0x2122, 2, 575, 97),
    ]);
}

#[cfg(feature = "cns")]
#[test]
fn cns1_vertical_aliases_use_their_adobe_overrides() {
    assert_pairs(&[
        ("B5pc-V", "B5pc-H", 0xA14B, 2, 13646, 110),
        ("UniCNS-UCS2-V", "UniCNS-UCS2-H", 0x2013, 2, 120, 121),
        ("ETen-B5-V", "ETen-B5-H", 0xA14B, 2, 13646, 110),
        ("CNS1-V", "CNS1-H", 0x212C, 2, 13646, 110),
        ("B5-V", "B5-H", 0xA14B, 2, 13646, 110),
        ("ETHK-B5-V", "ETHK-B5-H", 0xA14B, 2, 13646, 110),
        ("HKdla-B5-V", "HKdla-B5-H", 0xA14B, 2, 13646, 110),
        ("HKdlb-B5-V", "HKdlb-B5-H", 0xA14B, 2, 13646, 110),
        ("HKgccs-B5-V", "HKgccs-B5-H", 0xA14B, 2, 13646, 110),
        ("HKm314-B5-V", "HKm314-B5-H", 0xA14B, 2, 13646, 110),
        ("HKm471-B5-V", "HKm471-B5-H", 0xA14B, 2, 13646, 110),
        ("HKscs-B5-V", "HKscs-B5-H", 0xA14B, 2, 13646, 110),
    ]);
}

#[cfg(feature = "cns")]
#[test]
fn already_correct_cns_vertical_mappings_are_preserved() {
    for name in ["CNS2-H", "CNS2-V"] {
        let cmap = PredefinedCMap::by_name(name.as_bytes()).expect("CNS2 CMap");
        assert_eq!(cmap.cid(0x2121, 2), Some(5996), "{name}");
        assert_eq!(cmap.cid(0x2122, 2), Some(5997), "{name}");
    }
    let vertical = PredefinedCMap::by_name(b"CNS-EUC-V").expect("standalone CNS-EUC-V");
    let horizontal = PredefinedCMap::by_name(b"CNS-EUC-H").expect("CNS-EUC-H");
    assert_eq!(vertical.cid(0xA1AC, 2), Some(13646));
    assert_eq!(horizontal.cid(0xA1AC, 2), Some(110));
}

#[cfg(feature = "korean")]
#[test]
fn korea1_vertical_aliases_use_their_adobe_overrides() {
    assert_pairs(&[
        ("KSCms-UHC-V", "KSCms-UHC-H", 0xA1A2, 2, 8056, 102),
        ("UniKS-UCS2-V", "UniKS-UCS2-H", 0x3001, 2, 8056, 102),
        ("KSCms-UHC-HW-V", "KSCms-UHC-HW-H", 0xA1A2, 2, 8056, 102),
        ("KSCpc-EUC-V", "KSCpc-EUC-H", 0xA1A2, 2, 8056, 8283),
        ("KSC-EUC-V", "KSC-EUC-H", 0xA1A2, 2, 8056, 102),
        ("KSC-V", "KSC-H", 0x2122, 2, 8056, 102),
        ("KSC-Johab-V", "KSC-Johab-H", 0xD932, 2, 8056, 102),
    ]);
}

#[test]
fn digit_leading_public_usecmap_uses_vertical_overrides() {
    let vertical = EncodingCMap::parse(b"/90ms-RKSJ-V usecmap").expect("vertical base");
    let horizontal = EncodingCMap::parse(b"/90ms-RKSJ-H usecmap").expect("horizontal base");
    assert_eq!(vertical.cid(0x8141, 2), Some(7887));
    assert_eq!(horizontal.cid(0x8141, 2), Some(634));
    assert_eq!(vertical.cid(0x20, 1), Some(231), "inherited H fallback");
}
