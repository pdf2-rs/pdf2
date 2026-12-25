//! Every newly rendered predefined CMap agrees with Identity-H over the same CIDs.

mod common;

use pdf2::PredefinedCMap;

type Case = (&'static str, u32, u8, u32, u32, u32);

// Two literal codes and CIDs from the first multi-code `begincidrange` in each
// `vendor/adobe-cmaps/` source. These expectations do not come from the Rust
// generator or from the table being tested.
fn cases() -> Vec<Case> {
    let mut cases = vec![
        ("RKSJ-H", 0x20, 1, 231, 0x21, 232),
        ("78-RKSJ-H", 0x20, 1, 231, 0x21, 232),
        ("78-EUC-H", 0x20, 1, 231, 0x21, 232),
        ("83pv-RKSJ-H", 0x20, 1, 1, 0x21, 2),
        ("90pv-RKSJ-H", 0x20, 1, 1, 0x21, 2),
        ("78-H", 0x2121, 2, 633, 0x2122, 634),
        ("Ext-H", 0x2121, 2, 633, 0x2122, 634),
        ("78ms-RKSJ-H", 0x20, 1, 231, 0x21, 232),
        ("90msp-RKSJ-H", 0x20, 1, 1, 0x21, 2),
        ("Add-RKSJ-H", 0x20, 1, 231, 0x21, 232),
        ("Ext-RKSJ-H", 0x20, 1, 231, 0x21, 232),
        ("Add-H", 0x2121, 2, 633, 0x2122, 634),
        ("NWP-H", 0x2121, 2, 633, 0x2122, 634),
    ];
    #[cfg(feature = "gbk-core")]
    cases.push(("UniGB-UCS2-H", 0x20, 2, 1, 0x21, 2));
    #[cfg(feature = "gbk")]
    cases.extend([
        ("GBpc-EUC-H", 0x20, 1, 1, 0x21, 2),
        ("GBK2K-H", 0x20, 1, 1, 0x21, 2),
        ("GBT-EUC-H", 0x21, 1, 814, 0x22, 815),
        ("GBKp-EUC-H", 0x20, 1, 1, 0x21, 2),
        ("GBTpc-EUC-H", 0x20, 1, 1, 0x21, 2),
        ("GBT-H", 0x2121, 2, 96, 0x2122, 97),
    ]);
    #[cfg(feature = "cns")]
    cases.extend([
        ("UniCNS-UCS2-H", 0x20, 2, 1, 0x21, 2),
        ("ETen-B5-H", 0x20, 1, 13648, 0x21, 13649),
        ("CNS1-H", 0x2121, 2, 99, 0x2122, 100),
        ("B5-H", 0x20, 1, 13648, 0x21, 13649),
        ("CNS2-H", 0x2121, 2, 5996, 0x2122, 5997),
        ("ETHK-B5-H", 0x20, 1, 1, 0x21, 2),
        ("HKdla-B5-H", 0x20, 1, 1, 0x21, 2),
        ("HKdlb-B5-H", 0x20, 1, 1, 0x21, 2),
        ("HKgccs-B5-H", 0x20, 1, 1, 0x21, 2),
        ("HKm314-B5-H", 0x20, 1, 1, 0x21, 2),
        ("HKm471-B5-H", 0x20, 1, 1, 0x21, 2),
        ("HKscs-B5-H", 0x20, 1, 1, 0x21, 2),
    ]);
    #[cfg(feature = "korean")]
    cases.extend([
        ("UniKS-UCS2-H", 0x20, 2, 1, 0x21, 2),
        ("KSC-H", 0x2121, 2, 101, 0x2122, 102),
        ("KSC-Johab-H", 0x20, 1, 1, 0x21, 2),
        ("KSCms-UHC-HW-H", 0x20, 1, 8094, 0x21, 8095),
        ("KSCpc-EUC-H", 0x20, 1, 1, 0x21, 2),
    ]);
    cases
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("write hex");
    }
    out
}

fn content(codes: [(u32, u8); 2]) -> String {
    let mut bytes = Vec::new();
    for (code, width) in codes {
        let encoded = code.to_be_bytes();
        bytes.extend_from_slice(&encoded[4 - usize::from(width)..]);
    }
    format!("BT /F1 100 Tf 40 160 Td <{}> Tj ET", hex(&bytes))
}

fn assert_family(case: Case) {
    let (name, a, width, a_cid, b, b_cid) = case;
    let cmap = PredefinedCMap::by_name(name.as_bytes()).expect("predefined CMap is shipped");
    assert!(cmap.has_cid_mappings(), "{name}: missing CID appendix");
    assert_eq!(
        cmap.cid(a, width),
        Some(a_cid),
        "{name}: Adobe CID for {a:x}"
    );
    assert_eq!(
        cmap.cid(b, width),
        Some(b_cid),
        "{name}: Adobe CID for {b:x}"
    );

    let codes = [(a, width), (b, width)];
    let actual_content = content(codes);
    let mut bytes = Vec::new();
    for (code, width) in codes {
        let encoded = code.to_be_bytes();
        bytes.extend_from_slice(&encoded[4 - usize::from(width)..]);
    }
    assert_eq!(
        cmap.decode(&bytes).collect::<Vec<_>>(),
        codes,
        "{name}: adjacent code-space decoding"
    );

    let identity = format!("BT /F1 100 Tf 40 160 Td <{a_cid:04x}{b_cid:04x}> Tj ET");
    let entries = format!("/DW 1000 /W [{a_cid} [300] {b_cid} [700]] /WMode 0");
    common::predefined::assert_horizontal(
        &format!("/{name}"),
        &actual_content,
        &identity,
        &entries,
        &[(a_cid, 2), (b_cid, 1)],
        30.0,
    );
}

#[test]
fn every_remaining_predefined_cmap_matches_identity_rendering() {
    for case in cases() {
        assert_family(case);
    }
}
