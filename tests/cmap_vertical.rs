//! Vertical predefined CMaps: Adobe `-V` aliases split codes, extract the same
//! text as their `-H` counterparts, and propagate `/WMode 1` through direct
//! encodings and embedded `usecmap` bases.

use pdf2::{Document, EncodingCMap, Error};

fn pdf(objects: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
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
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) + 1;
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\n").as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    out
}

fn stream(data: &str) -> Vec<u8> {
    format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len()).into_bytes()
}

fn page_objects(content: &str, font_encoding: &str, extra: Vec<(u32, Vec<u8>)>) -> Vec<u8> {
    let content_stream = stream(content);
    let descendant = "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test \
                      /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 0 >> \
                      /DW 1000 >>";
    let font = format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /Test {font_encoding} \
         /DescendantFonts [6 0 R] >>"
    );
    let mut objects: Vec<(u32, Vec<u8>)> = vec![
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 400] /Contents 4 0 R \
              /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_vec(),
        ),
        (4, content_stream),
        (5, font.into_bytes()),
        (6, descendant.as_bytes().to_vec()),
    ];
    objects.extend(extra);
    pdf(&objects)
}

fn document(encoding: &str, descendant: &str, content: &str) -> Document {
    let mut bytes = page_objects(content, &format!("/Encoding /{encoding}"), vec![]);
    // Replace the generic descendant with the test's own.
    let at = bytes
        .windows(b"6 0 obj".len())
        .position(|w| w == b"6 0 obj")
        .expect("object 6");
    let end = bytes[at..]
        .windows(b"endobj".len())
        .position(|w| w == b"endobj")
        .expect("endobj");
    let replacement = format!("6 0 obj\n{descendant}\n");
    bytes.splice(at..at + end, replacement.bytes());
    Document::open(bytes).expect("document opens")
}

fn embedded_document(cmap: &str, descendant: &str, content: &str) -> Document {
    let mut bytes = page_objects(content, "/Encoding 7 0 R", vec![(7, stream(cmap))]);
    let at = bytes
        .windows(b"6 0 obj".len())
        .position(|w| w == b"6 0 obj")
        .expect("object 6");
    let end = bytes[at..]
        .windows(b"endobj".len())
        .position(|w| w == b"endobj")
        .expect("endobj");
    let replacement = format!("6 0 obj\n{descendant}\n");
    bytes.splice(at..at + end, replacement.bytes());
    Document::open(bytes).expect("document opens")
}

fn extract(document: &Document) -> String {
    let page = document.page(0).expect("page");
    document.extract_text(&page).expect("text")
}

fn extract_with(encoding: &str, codes: &str) -> String {
    let content = format!("BT /F1 12 Tf 10 50 Td <{codes}> Tj ET");
    extract(&document(encoding, "<< /DW 1000 >>", &content))
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{what}: got {actual}, expected {expected}"
    );
}

#[test]
fn japan1_vertical_names_extract_the_same_text_as_horizontal() {
    for (horizontal, vertical, codes, expected) in [
        (
            "90ms-RKSJ-H",
            "90ms-RKSJ-V",
            "93 FA 96 7B 8C EA 83 65 83 58 83 67",
            "日本語テスト",
        ),
        (
            "EUC-H",
            "EUC-V",
            "C6 FC CB DC B8 EC A5 C6 A5 B9 A5 C8",
            "日本語テスト",
        ),
        (
            "RKSJ-H",
            "RKSJ-V",
            "93 FA 96 7B 8C EA 83 65 83 58 83 67",
            "日本語テスト",
        ),
        (
            "78-RKSJ-H",
            "78-RKSJ-V",
            "93 FA 96 7B 8C EA 83 65 83 58 83 67",
            "日本語テスト",
        ),
        (
            "78-EUC-H",
            "78-EUC-V",
            "C6 FC CB DC B8 EC A5 C6 A5 B9 A5 C8",
            "日本語テスト",
        ),
        ("78-H", "78-V", "21 22 21 23 21 24 21 25", "、。，．"),
        ("Ext-H", "Ext-V", "21 22 21 23 21 24 21 25", "、。，．"),
        ("Add-H", "Add-V", "21 22 21 23 21 24", "、。，"),
        ("NWP-H", "NWP-V", "21 22 21 23 21 24", "、。，"),
        ("UniJIS-UCS2-H", "UniJIS-UCS2-V", "65 E5 67 2C", "日本"),
    ] {
        assert_eq!(
            extract_with(horizontal, codes),
            expected,
            "{horizontal} baseline"
        );
        assert_eq!(
            extract_with(vertical, codes),
            expected,
            "{vertical} shares the code-to-text table"
        );
    }
}

#[test]
fn vertical_predefined_names_are_case_insensitive() {
    assert_eq!(
        extract_with("90MS-RKSJ-V", "93 FA 96 7B"),
        "日本",
        "upper-case vertical alias"
    );
    assert_eq!(extract_with("Euc-V", "C6 FC CB DC"), "日本");
    assert_eq!(extract_with("unijis-ucs2-v", "65 E5 67 2C"), "日本");
}

#[test]
fn vertical_predefined_code_splitting_and_usecmap() {
    let cmap = EncodingCMap::parse(b"/90ms-RKSJ-V usecmap").expect("shipped vertical base");
    assert!(cmap.vertical());
    assert_eq!(cmap.code_lengths(), &[1, 2]);
    assert_eq!(cmap.max_code_length(), 2);
    assert_eq!(cmap.text(0x93FA, 2), Some('日'));
    assert_eq!(cmap.text(0x93FA, 1), None);
    let codes: Vec<(u32, u8)> = cmap.decode(&[0x93, 0xFA, 0x48, 0x69]).collect();
    assert_eq!(codes, vec![(0x93FA, 2), (0x48, 1), (0x69, 1)]);

    let upper = EncodingCMap::parse(b"/90MS-RKSJ-V usecmap").expect("case-insensitive");
    assert!(upper.vertical());

    let content = "BT /F1 12 Tf 100 300 Td <93FA 967B> Tj ET";
    let doc = embedded_document(
        "/90ms-RKSJ-V usecmap\nendcmap\n",
        "<< /DW 1000 /DW2 [880 -1500] >>",
        content,
    );
    assert_eq!(extract(&doc), "日本");
    let span = doc
        .spans(&doc.page(0).expect("page"))
        .expect("spans")
        .remove(0);
    close(span.bounds.x0, 94.0, "embedded vertical x0");
    close(span.bounds.x1, 106.0, "embedded vertical x1");
    close(span.bounds.y0, 264.0, "embedded vertical y0");
    close(span.bounds.y1, 300.0, "embedded vertical y1");
}

#[test]
fn vertical_predefined_advances_use_dw2_and_w2() {
    let content = "BT /F1 12 Tf 100 700 Td <93FA 967B> Tj ET";
    let doc = document("90ms-RKSJ-V", "<< /DW 1000 /DW2 [880 -1500] >>", content);
    assert_eq!(extract(&doc), "日本");
    let span = doc
        .spans(&doc.page(0).expect("page"))
        .expect("spans")
        .remove(0);
    close(span.bounds.x0, 94.0, "column x0");
    close(span.bounds.x1, 106.0, "column x1");
    // Two glyphs at -1500/1000 em of 12 pt: 36 pt down the column.
    close(span.bounds.y0, 664.0, "DW2 y0");
    close(span.bounds.y1, 700.0, "DW2 y1");

    let doc = document(
        "90ms-RKSJ-V",
        "<< /DW 1000 /W2 [0 65535 -500 300 800] >>",
        content,
    );
    assert_eq!(extract(&doc), "日本");
    let span = doc
        .spans(&doc.page(0).expect("page"))
        .expect("spans")
        .remove(0);
    // The /W2 range overrides /DW2: two glyphs at -500/1000 em: 12 pt.
    close(span.bounds.y0, 688.0, "W2 y0");
    close(span.bounds.y1, 700.0, "W2 y1");
}

#[cfg(feature = "gbk-core")]
#[test]
fn gb1_core_vertical_names_extract_the_same_text_as_horizontal() {
    let codes = "D6 D0 CE C4 D3 8B CB E3 99 43";
    assert_eq!(extract_with("GBK-EUC-H", codes), "中文計算機");
    assert_eq!(extract_with("GBK-EUC-V", codes), "中文計算機");
    assert_eq!(extract_with("UniGB-UCS2-V", "4E 2D"), "中");
    let cmap = EncodingCMap::parse(b"/GBK-EUC-V usecmap").expect("shipped vertical base");
    assert!(cmap.vertical());
    assert_eq!(cmap.code_lengths(), &[1, 2]);
}

#[cfg(feature = "gbk")]
#[test]
fn gb1_extended_vertical_names_extract_the_same_text_as_horizontal() {
    let codes = "21 21 21 22 21 23";
    assert_eq!(extract_with("GBT-H", codes), "\u{3000}、。");
    assert_eq!(extract_with("GBT-V", codes), "\u{3000}、。");
}

#[cfg(feature = "cns")]
#[test]
fn cns1_vertical_names_extract_the_same_text_as_horizontal() {
    for (horizontal, vertical, codes, expected) in [
        (
            "B5pc-H",
            "B5pc-V",
            "C1 63 C5 E9 A4 A4 A4 E5 AD 70 BA E2 BE F7",
            "繁體中文計算機",
        ),
        (
            "CNS-EUC-H",
            "CNS-EUC-V",
            "A1 A1 A1 A2 A1 A3 A1 A4",
            "\u{3000}，、。",
        ),
        (
            "CNS1-H",
            "CNS1-V",
            "21 21 21 22 21 23 21 24",
            "\u{3000}，、。",
        ),
        ("B5-H", "B5-V", "A1 40 A1 41 A1 42 A1 43", "\u{3000}，、。"),
        ("CNS2-H", "CNS2-V", "21 21 21 22 21 23", "乂乜凵"),
    ] {
        assert_eq!(extract_with(horizontal, codes), expected);
        assert_eq!(extract_with(vertical, codes), expected);
    }
    assert_eq!(extract_with("UniCNS-UCS2-V", "4E 2D"), "中");
    let cmap = EncodingCMap::parse(b"/CNS-EUC-V usecmap").expect("shipped vertical base");
    assert!(cmap.vertical());
    assert_eq!(cmap.code_lengths(), &[1, 2]);
    assert_eq!(cmap.text(0xA1A1, 2), Some('\u{3000}'));
    let codes: Vec<(u32, u8)> = cmap.decode(&[0xA1, 0xA1, 0xA1, 0xA2]).collect();
    assert_eq!(codes, vec![(0xA1A1, 2), (0xA1A2, 2)]);
    assert_eq!(
        extract_with("cns-euc-v", "A1 A1 A1 A2"),
        "\u{3000}，",
        "lower-case vertical alias"
    );
}

#[cfg(feature = "korean")]
#[test]
fn korea1_vertical_names_extract_the_same_text_as_horizontal() {
    for (horizontal, vertical, codes, expected) in [
        (
            "KSCms-UHC-H",
            "KSCms-UHC-V",
            "BE C8 B3 E7 C7 CF BC BC BF E4",
            "안녕하세요",
        ),
        ("KSC-H", "KSC-V", "21 2C 21 2D", "＼～"),
        ("KSC-Johab-H", "KSC-Johab-V", "84 42 84 43 84 44", "ㄱㄲㄳ"),
    ] {
        assert_eq!(extract_with(horizontal, codes), expected);
        assert_eq!(extract_with(vertical, codes), expected);
    }
    assert_eq!(extract_with("UniKS-UCS2-V", "D5 5C"), "한");
    let cmap = EncodingCMap::parse(b"/KSCms-UHC-V usecmap").expect("shipped vertical base");
    assert!(cmap.vertical());
    assert_eq!(cmap.code_lengths(), &[1, 2]);
}

#[test]
fn unknown_vertical_predefined_names_are_refused() {
    // Adobe ships no 83pv-RKSJ-V; refuse it instead of borrowing another table.
    for name in ["83pv-RKSJ-V", "83PV-RKSJ-V", "91pv-RKSJ-V", "NoSuch-V"] {
        let content = "BT /F1 12 Tf 10 50 Td <41> Tj ET";
        let doc = document(name, "<< /DW 1000 >>", content);
        let page = doc.page(0).expect("page");
        let error = doc
            .extract_text(&page)
            .expect_err("unshipped vertical name");
        assert!(
            matches!(error, Error::Unsupported { .. }),
            "{name}: {error}"
        );
        assert!(
            error.to_string().contains("CMap-encoded composite"),
            "{name}: {error}"
        );
        let cmap_text = format!("/{name} usecmap");
        let error = EncodingCMap::parse(cmap_text.as_bytes()).expect_err("unshipped usecmap");
        assert!(
            matches!(error, Error::Unsupported { .. }),
            "{name}: {error}"
        );
    }
}
