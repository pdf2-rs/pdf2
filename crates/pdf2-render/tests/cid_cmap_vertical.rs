//! Vertical predefined aliases must render their Adobe V CIDs, not H CIDs.

mod common;

fn assert_case(
    encoding: &str,
    content: &str,
    identity_content: &str,
    entries: &str,
    cids: [u32; 2],
    first_advance: f64,
) {
    common::predefined::assert_vertical(
        encoding,
        content,
        identity_content,
        entries,
        &[(cids[0], 2), (cids[1], 1)],
        first_advance,
    );
}

#[test]
fn japan1_vertical_overrides_drive_cid_to_gid_and_vertical_metrics() {
    assert_case(
        "/90ms-RKSJ-V",
        "BT /F1 100 Tf 40 360 Td <81418142> Tj ET",
        "BT /F1 100 Tf 40 360 Td <1ecf1ed0> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] \
         /W2 [7887 [-800 0 0] 7888 [-600 0 0]]",
        [7887, 7888],
        80.0,
    );
    assert_case(
        "/UniJIS-UCS2-V",
        "BT /F1 100 Tf 40 360 Td <30013002> Tj ET",
        "BT /F1 100 Tf 40 360 Td <1ecf1ed0> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -700]",
        [7887, 7888],
        70.0,
    );
}

#[cfg(feature = "gbk-core")]
#[test]
fn gb1_vertical_overrides_drive_cid_to_gid_and_vertical_metrics() {
    assert_case(
        "/GBK-EUC-V",
        "BT /F1 100 Tf 40 360 Td <a1b2a1b3> Tj ET",
        "BT /F1 100 Tf 40 360 Td <02460247> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] \
         /W2 [582 [-800 0 0] 583 [-600 0 0]]",
        [582, 583],
        80.0,
    );
    assert_case(
        "/UniGB-UCS2-V",
        "BT /F1 100 Tf 40 360 Td <30013002> Tj ET",
        "BT /F1 100 Tf 40 360 Td <023f023e> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -600]",
        [575, 574],
        60.0,
    );
}

#[cfg(feature = "cns")]
#[test]
fn cns1_vertical_overrides_drive_cid_to_gid_and_vertical_metrics() {
    assert_case(
        "/B5pc-V",
        "BT /F1 100 Tf 40 360 Td <a15da15e> Tj ET",
        "BT /F1 100 Tf 40 360 Td <00820083> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] \
         /W2 [130 [-800 0 0] 131 [-600 0 0]]",
        [130, 131],
        80.0,
    );
    assert_case(
        "/UniCNS-UCS2-V",
        "BT /F1 100 Tf 40 360 Td <20132014> Tj ET",
        "BT /F1 100 Tf 40 360 Td <0078007a> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] \
         /W2 [120 [-800 0 0] 122 [-600 0 0]]",
        [120, 122],
        80.0,
    );
}

#[cfg(feature = "korean")]
#[test]
fn korea1_vertical_overrides_drive_cid_to_gid_and_vertical_metrics() {
    assert_case(
        "/KSCms-UHC-V",
        "BT /F1 100 Tf 40 360 Td <a1a2a1a3> Tj ET",
        "BT /F1 100 Tf 40 360 Td <1f781f79> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] \
         /W2 [8056 [-800 0 0] 8057 [-600 0 0]]",
        [8056, 8057],
        80.0,
    );
    assert_case(
        "/UniKS-UCS2-V",
        "BT /F1 100 Tf 40 360 Td <30013002> Tj ET",
        "BT /F1 100 Tf 40 360 Td <1f781f79> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -700]",
        [8056, 8057],
        70.0,
    );
}
