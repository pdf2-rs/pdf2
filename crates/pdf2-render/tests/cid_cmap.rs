//! Rendering Type 0 fonts whose `/Encoding` is an embedded CMap stream.
//!
//! The CMap maps one- and two-byte codes to CIDs; `/W` and `/CIDToGIDMap` are
//! indexed by those CIDs. The proof is ink on the canvas, no `font:Type0-cmap`
//! note, and traced glyph positions matching the CID advances.

mod common;

use common::FONT_PROGRAM;
use pdf2::Document;
use pdf2_render::{
    RenderOptions, RenderedPage, TracedPage, render_page_number, render_page_number_traced,
};

fn pdf(
    cmap_wmode: Option<i64>,
    descendant_wmode: Option<i64>,
    widths: &str,
    content: &str,
) -> Vec<u8> {
    let wmode = cmap_wmode
        .map(|value| format!("/WMode {value} def\n"))
        .unwrap_or_default();
    let cmap = format!(
        "\
/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
/CMapName /Embedded-H def\n{wmode}\
2 begincodespacerange\n<00> <7F>\n<8000> <FFFF>\nendcodespacerange\n\
3 begincidchar\n<41> 2\n<42> 1\n<8001> 2\nendcidchar\n\
endcmap\nend\nend\n"
    );
    let descendant_wmode = descendant_wmode
        .map(|value| format!(" /WMode {value}"))
        .unwrap_or_default();
    let stream = |dict: String, data: &[u8]| {
        let mut out = format!("{dict}\nstream\n").into_bytes();
        out.extend_from_slice(data);
        out.extend_from_slice(b"\nendstream");
        out
    };
    let objects: Vec<(u32, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (
            4,
            stream(format!("<< /Length {} >>", content.len()), content.as_bytes()),
        ),
        (
            5,
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Pdf2Fixture /Encoding 9 0 R \
              /DescendantFonts [6 0 R] >>"
                .to_vec(),
        ),
        (
            6,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Pdf2Fixture \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000 /W {widths}{descendant_wmode} >>"
            )
            .into_bytes(),
        ),
        (
            7,
            b"<< /Type /FontDescriptor /FontName /Pdf2Fixture /Flags 4 \
              /FontBBox [0 -200 600 750] /ItalicAngle 0 /Ascent 800 /Descent -200 \
              /CapHeight 700 /StemV 80 /MissingWidth 600 /FontFile2 8 0 R >>"
                .to_vec(),
        ),
        (
            8,
            stream(
                format!(
                    "<< /Length1 {} /Length {} >>",
                    FONT_PROGRAM.len(),
                    FONT_PROGRAM.len()
                ),
                FONT_PROGRAM,
            ),
        ),
        (
            9,
            stream(
                format!("<< /Length {} >>", cmap.len()),
                cmap.as_bytes(),
            ),
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in &objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects.len() + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn render(bytes: Vec<u8>) -> (RenderedPage, TracedPage) {
    let document = Document::open(bytes).expect("open");
    let page = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    let traced =
        render_page_number_traced(&document, 0, &RenderOptions::default()).expect("render traced");
    (page, traced)
}

fn ink(rendered: &RenderedPage) -> usize {
    let white = [255_u8, 255, 255, 255];
    let mut count = 0;
    for y in 0..rendered.canvas.height() {
        for x in 0..rendered.canvas.width() {
            if rendered.canvas.pixel(x, y) != Some(white) {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn an_embedded_cmap_font_draws_its_glyphs_at_cid_widths() {
    // Codes: 0x41 -> CID 2, 0x8001 -> CID 2, 0x42 -> CID 1. CID 2 advances
    // 700/1000 em and CID 1 advances 300/1000 em; at 100 pt the first two
    // glyphs are therefore 70 pt apart.
    let (page, traced) = render(pdf(
        None,
        None,
        "[1 [300] 2 [700]]",
        "BT /F1 100 Tf 40 160 Td <41 8001 42> Tj ET",
    ));
    let report = page.report.to_string();
    assert!(
        !report.contains("font:Type0-cmap"),
        "the embedded CMap is drawn: {report}"
    );
    assert_eq!(report, "all operators supported", "{report}");
    assert!(ink(&page) > 100, "the glyph outlines paint ink");
    assert_eq!(traced.glyphs.len(), 3, "all three codes draw a glyph");
    let (a, b) = (&traced.glyphs[0], &traced.glyphs[1]);
    let (b, c) = (b, &traced.glyphs[2]);
    assert!(
        (b.x - a.x - 70.0).abs() < 0.5,
        "the first advance is CID 2's 700/1000 em: {:?}",
        (a.x, b.x)
    );
    assert!(
        (c.x - b.x - 70.0).abs() < 0.5,
        "the second advance is also CID 2's: {:?}",
        (b.x, c.x)
    );
    assert!(
        (b.y - a.y).abs() < 0.5 && (c.y - b.y).abs() < 0.5,
        "horizontal writing keeps one baseline"
    );
}

#[test]
fn wmode_from_the_cmap_or_the_descendant_advances_down() {
    for (cmap_wmode, descendant_wmode) in [(Some(1), None), (None, Some(1))] {
        let (page, traced) = render(pdf(
            cmap_wmode,
            descendant_wmode,
            "[1 [300] 2 [700]]",
            "BT /F1 100 Tf 40 160 Td <41 8001> Tj ET",
        ));
        assert_eq!(
            page.report.to_string(),
            "all operators supported",
            "cmap {cmap_wmode:?}, descendant {descendant_wmode:?}"
        );
        assert_eq!(traced.glyphs.len(), 2);
        let (a, b) = (&traced.glyphs[0], &traced.glyphs[1]);
        assert!(
            (b.x - a.x).abs() < 0.5,
            "vertical writing stays in one column: {:?}",
            (a.x, b.x)
        );
        assert!(
            (a.y - b.y - 100.0).abs() < 0.5,
            "the pen moves one /DW2 em (100 pt) down: {:?}",
            (a.y, b.y)
        );
    }
}

#[test]
fn a_malformed_embedded_cmap_is_reported_not_silently_blank() {
    let mut bytes = pdf(
        None,
        None,
        "[1 [300] 2 [700]]",
        "BT /F1 100 Tf 40 160 Td <41> Tj ET",
    );
    // Corrupt the CMap program's first section keyword in the stream.
    let marker = b"begincodespacerange";
    let at = bytes
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("cmap has a codespacerange");
    bytes[at] = b'X';
    let document = Document::open(bytes).expect("open");
    let page = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(page.report.to_string(), "font:Type0-cmap×1");
}

#[test]
fn a_predefined_90ms_rksj_font_maps_codes_through_cids_to_gids() {
    // 90ms-RKSJ-H maps one-byte 20/21 to CIDs 231/232. The stream swaps their
    // glyphs (B then A), and their CID widths are 300/700 rather than the
    // TrueType program's own 600. Identity-H over those CIDs is the oracle.
    let entries = "/DW 1000 /W [231 [300] 232 [700]] /WMode 0";
    common::predefined::assert_horizontal(
        "/90ms-RKSJ-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <00e700e8> Tj ET",
        entries,
        &[(231, 2), (232, 1)],
        30.0,
    );
}

#[test]
fn a_predefined_unijis_ucs2_font_uses_cid_dw_and_gids() {
    // UCS-2 0020/0021 map to CIDs 1/2. CID 1 has no /W entry, so its 400 /DW
    // advance is visible; the swapped GIDs and pixels must match Identity-H.
    common::predefined::assert_horizontal(
        "/UniJIS-UCS2-H",
        "BT /F1 100 Tf 40 160 Td <00200021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <00010002> Tj ET",
        "/DW 400 /W [2 [700]] /WMode 0",
        &[(1, 2), (2, 1)],
        40.0,
    );
}

#[cfg(feature = "gbk-core")]
#[test]
fn a_predefined_gbk_font_maps_codes_through_cids_to_gids() {
    // GBK-EUC-H maps 21/22 to CIDs 814/815 (0x32e/0x32f).
    common::predefined::assert_horizontal(
        "/GBK-EUC-H",
        "BT /F1 100 Tf 40 160 Td <2122> Tj ET",
        "BT /F1 100 Tf 40 160 Td <032e032f> Tj ET",
        "/DW 1000 /W [814 [300] 815 [700]] /WMode 0",
        &[(814, 2), (815, 1)],
        30.0,
    );
}

#[cfg(feature = "cns")]
#[test]
fn a_predefined_b5pc_font_maps_codes_through_cids_to_gids() {
    common::predefined::assert_horizontal(
        "/B5pc-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <00010002> Tj ET",
        "/DW 1000 /W [1 [300] 2 [700]] /WMode 0",
        &[(1, 2), (2, 1)],
        30.0,
    );
}

#[cfg(feature = "korean")]
#[test]
fn a_predefined_kscms_uhc_font_maps_codes_through_cids_to_gids() {
    common::predefined::assert_horizontal(
        "/KSCms-UHC-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <00010002> Tj ET",
        "/DW 1000 /W [1 [300] 2 [700]] /WMode 0",
        &[(1, 2), (2, 1)],
        30.0,
    );
}

#[test]
fn a_predefined_euc_font_maps_codes_through_cids_to_gids() {
    // Adobe EUC-H maps <20> and <21> to CIDs 231 and 232.
    common::predefined::assert_horizontal(
        "/EUC-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <00e700e8> Tj ET",
        "/DW 1000 /W [231 [300] 232 [700]] /WMode 0",
        &[(231, 2), (232, 1)],
        30.0,
    );
}

#[cfg(feature = "gbk")]
#[test]
fn a_predefined_gb_euc_font_maps_codes_through_cids_to_gids() {
    // Adobe GB-EUC-H maps <20> to CID 7716 and <21> to CID 814.
    common::predefined::assert_horizontal(
        "/GB-EUC-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <1e24032e> Tj ET",
        "/DW 1000 /W [814 [700] 7716 [300]] /WMode 0",
        &[(7716, 2), (814, 1)],
        30.0,
    );
}

#[cfg(feature = "cns")]
#[test]
fn a_predefined_cns_euc_font_maps_codes_through_cids_to_gids() {
    // Adobe CNS-EUC-H maps <20> and <21> to CIDs 13648 and 13649.
    common::predefined::assert_horizontal(
        "/CNS-EUC-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <35503551> Tj ET",
        "/DW 1000 /W [13648 [300] 13649 [700]] /WMode 0",
        &[(13648, 2), (13649, 1)],
        30.0,
    );
}

#[cfg(feature = "korean")]
#[test]
fn a_predefined_ksc_euc_font_maps_codes_through_cids_to_gids() {
    // Adobe KSC-EUC-H maps <20> and <21> to CIDs 8094 and 8095.
    common::predefined::assert_horizontal(
        "/KSC-EUC-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 160 Td <1f9e1f9f> Tj ET",
        "/DW 1000 /W [8094 [300] 8095 [700]] /WMode 0",
        &[(8094, 2), (8095, 1)],
        30.0,
    );
}

#[test]
fn a_predefined_euc_vertical_alias_uses_cid_metrics() {
    common::predefined::assert_vertical(
        "/EUC-V",
        "BT /F1 100 Tf 40 360 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 360 Td <00e700e8> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] /W2 [231 [-800 0 0] 232 [-600 0 0]]",
        &[(231, 2), (232, 1)],
        80.0,
    );
}

#[cfg(feature = "cns")]
#[test]
fn a_predefined_cns_euc_vertical_alias_uses_cid_metrics() {
    common::predefined::assert_vertical(
        "/CNS-EUC-V",
        "BT /F1 100 Tf 40 360 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 360 Td <35503551> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] /W2 [13648 [-800 0 0] 13649 [-600 0 0]]",
        &[(13648, 2), (13649, 1)],
        80.0,
    );
}

#[test]
fn a_text_only_predefined_cmap_is_still_honestly_reported() {
    let document = Document::open(common::predefined::pdf(
        "/RKSJ-H",
        "BT /F1 100 Tf 40 160 Td <2021> Tj ET",
        "/DW 1000 /WMode 0",
        &[(1, 2), (2, 1)],
    ))
    .expect("open");
    let page = render_page_number(&document, 0, &RenderOptions::default()).expect("render");
    assert_eq!(page.report.to_string(), "font:Type0-cmap×1");
}

#[cfg(feature = "gbk-core")]
#[test]
fn a_predefined_gbk_vertical_alias_uses_cid_metrics() {
    common::predefined::assert_vertical(
        "/GBK-EUC-V",
        "BT /F1 100 Tf 40 360 Td <2122> Tj ET",
        "BT /F1 100 Tf 40 360 Td <032e032f> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] /W2 [814 [-800 0 0]]",
        &[(814, 2), (815, 1)],
        80.0,
    );
}

#[cfg(feature = "cns")]
#[test]
fn a_predefined_b5pc_vertical_alias_uses_cid_metrics() {
    common::predefined::assert_vertical(
        "/B5pc-V",
        "BT /F1 100 Tf 40 360 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 360 Td <00010002> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] /W2 [1 [-800 0 0]]",
        &[(1, 2), (2, 1)],
        80.0,
    );
}

#[cfg(feature = "korean")]
#[test]
fn a_predefined_kscms_vertical_alias_uses_cid_metrics() {
    common::predefined::assert_vertical(
        "/KSCms-UHC-V",
        "BT /F1 100 Tf 40 360 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 360 Td <00010002> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -1000] /W2 [1 [-800 0 0]]",
        &[(1, 2), (2, 1)],
        80.0,
    );
}

#[test]
fn a_predefined_vertical_alias_uses_cid_w2_metrics() {
    // The -V alias selects vertical writing without descendant /WMode 1. CIDs
    // 231/232 come from 90ms-RKSJ codes 20/21; /W2 makes the first advance 80.
    let entries = "/DW 1000 /W [231 [300] 232 [700]] /WMode 0 \
                   /DW2 [880 -1000] /W2 [231 [-800 0 0] 232 [-600 0 0]]";
    common::predefined::assert_vertical(
        "/90ms-RKSJ-V",
        "BT /F1 100 Tf 40 360 Td <2021> Tj ET",
        "BT /F1 100 Tf 40 360 Td <00e700e8> Tj ET",
        entries,
        &[(231, 2), (232, 1)],
        80.0,
    );
}

#[test]
fn a_predefined_unijis_vertical_alias_uses_dw2() {
    common::predefined::assert_vertical(
        "/UniJIS-UCS2-V",
        "BT /F1 100 Tf 40 360 Td <00200021> Tj ET",
        "BT /F1 100 Tf 40 360 Td <00010002> Tj ET",
        "/DW 1000 /WMode 0 /DW2 [880 -700]",
        &[(1, 2), (2, 1)],
        70.0,
    );
}
