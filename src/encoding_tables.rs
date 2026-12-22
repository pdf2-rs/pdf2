//! Static simple-font code → character tables.
//!
//! The base encodings are fixed: keeping them in `const` arrays lets
//! [`crate::encoding::Encoding`] clone them without allocating, and lets a
//! font without `/Differences` reuse the same table for every page.

/// `StandardEncoding` (§D.2): ASCII with the two quote glyphs in their Adobe
/// positions.
pub(crate) const STANDARD: [Option<char>; 256] = standard();

/// `WinAnsiEncoding`: Latin-1 with the `0x80..=0x9F` range replaced by the
/// Windows-1252 punctuation block (§D.2).
pub(crate) const WIN_ANSI: [Option<char>; 256] = win_ansi();

/// `MacRomanEncoding` (Annex D.2): ASCII keeps its characters (including the
/// straight apostrophe, unlike StandardEncoding's quoteright), and the upper
/// half is the PDF Mac Roman table, which differs from Mac OS Roman in two
/// documented places: `0xCA` is `space` and `0xDB` is `currency` (U+00A4).
pub(crate) const MAC_ROMAN: [Option<char>; 256] = mac_roman();

/// `PDFDocEncoding` (Annex D, Table D.2).
pub(crate) const PDFDOC: [Option<char>; 256] = pdfdoc();

const fn standard() -> [Option<char>; 256] {
    let mut encoding = [None; 256];
    let mut code = 32_u8;
    while code <= 126 {
        encoding[code as usize] = Some(code as char);
        code += 1;
    }
    encoding[0x27] = Some('\u{2019}'); // quoteright
    encoding[0x60] = Some('\u{2018}'); // quoteleft
    encoding
}

const fn win_ansi() -> [Option<char>; 256] {
    let mut encoding = [None; 256];
    let mut code = 0_u8;
    loop {
        encoding[code as usize] = match code {
            0x80 => Some('\u{20AC}'),
            0x82 => Some('\u{201A}'),
            0x83 => Some('\u{0192}'),
            0x84 => Some('\u{201E}'),
            0x85 => Some('\u{2026}'),
            0x86 => Some('\u{2020}'),
            0x87 => Some('\u{2021}'),
            0x88 => Some('\u{02C6}'),
            0x89 => Some('\u{2030}'),
            0x8A => Some('\u{0160}'),
            0x8B => Some('\u{2039}'),
            0x8C => Some('\u{0152}'),
            0x8E => Some('\u{017D}'),
            0x91 => Some('\u{2018}'),
            0x92 => Some('\u{2019}'),
            0x93 => Some('\u{201C}'),
            0x94 => Some('\u{201D}'),
            0x95 => Some('\u{2022}'),
            0x96 => Some('\u{2013}'),
            0x97 => Some('\u{2014}'),
            0x98 => Some('\u{02DC}'),
            0x99 => Some('\u{2122}'),
            0x9A => Some('\u{0161}'),
            0x9B => Some('\u{203A}'),
            0x9C => Some('\u{0153}'),
            0x9E => Some('\u{017E}'),
            0x9F => Some('\u{0178}'),
            0x81 | 0x8D | 0x8F | 0x90 | 0x9D => None,
            _ => Some(code as char),
        };
        if code == 255 {
            break;
        }
        code += 1;
    }
    encoding
}

const fn mac_roman() -> [Option<char>; 256] {
    const HIGH: [Option<char>; 128] = [
        Some('\u{00C4}'),
        Some('\u{00C5}'),
        Some('\u{00C7}'),
        Some('\u{00C9}'),
        Some('\u{00D1}'),
        Some('\u{00D6}'),
        Some('\u{00DC}'),
        Some('\u{00E1}'),
        Some('\u{00E0}'),
        Some('\u{00E2}'),
        Some('\u{00E4}'),
        Some('\u{00E3}'),
        Some('\u{00E5}'),
        Some('\u{00E7}'),
        Some('\u{00E9}'),
        Some('\u{00E8}'),
        Some('\u{00EA}'),
        Some('\u{00EB}'),
        Some('\u{00ED}'),
        Some('\u{00EC}'),
        Some('\u{00EE}'),
        Some('\u{00EF}'),
        Some('\u{00F1}'),
        Some('\u{00F3}'),
        Some('\u{00F2}'),
        Some('\u{00F4}'),
        Some('\u{00F6}'),
        Some('\u{00F5}'),
        Some('\u{00FA}'),
        Some('\u{00F9}'),
        Some('\u{00FB}'),
        Some('\u{00FC}'),
        Some('\u{2020}'),
        Some('\u{00B0}'),
        Some('\u{00A2}'),
        Some('\u{00A3}'),
        Some('\u{00A7}'),
        Some('\u{2022}'),
        Some('\u{00B6}'),
        Some('\u{00DF}'),
        Some('\u{00AE}'),
        Some('\u{00A9}'),
        Some('\u{2122}'),
        Some('\u{00B4}'),
        Some('\u{00A8}'),
        Some('\u{2260}'),
        Some('\u{00C6}'),
        Some('\u{00D8}'),
        Some('\u{221E}'),
        Some('\u{00B1}'),
        Some('\u{2264}'),
        Some('\u{2265}'),
        Some('\u{00A5}'),
        Some('\u{00B5}'),
        Some('\u{2202}'),
        Some('\u{2211}'),
        Some('\u{220F}'),
        Some('\u{03C0}'),
        Some('\u{222B}'),
        Some('\u{00AA}'),
        Some('\u{00BA}'),
        Some('\u{2126}'),
        Some('\u{00E6}'),
        Some('\u{00F8}'),
        Some('\u{00BF}'),
        Some('\u{00A1}'),
        Some('\u{00AC}'),
        Some('\u{221A}'),
        Some('\u{0192}'),
        Some('\u{2248}'),
        Some('\u{2206}'),
        Some('\u{00AB}'),
        Some('\u{00BB}'),
        Some('\u{2026}'),
        Some('\u{0020}'),
        Some('\u{00C0}'),
        Some('\u{00C3}'),
        Some('\u{00D5}'),
        Some('\u{0152}'),
        Some('\u{0153}'),
        Some('\u{2013}'),
        Some('\u{2014}'),
        Some('\u{201C}'),
        Some('\u{201D}'),
        Some('\u{2018}'),
        Some('\u{2019}'),
        Some('\u{00F7}'),
        Some('\u{25CA}'),
        Some('\u{00FF}'),
        Some('\u{0178}'),
        Some('\u{2044}'),
        Some('\u{00A4}'),
        Some('\u{2039}'),
        Some('\u{203A}'),
        Some('\u{FB01}'),
        Some('\u{FB02}'),
        Some('\u{2021}'),
        Some('\u{00B7}'),
        Some('\u{201A}'),
        Some('\u{201E}'),
        Some('\u{2030}'),
        Some('\u{00C2}'),
        Some('\u{00CA}'),
        Some('\u{00C1}'),
        Some('\u{00CB}'),
        Some('\u{00C8}'),
        Some('\u{00CD}'),
        Some('\u{00CE}'),
        Some('\u{00CF}'),
        Some('\u{00CC}'),
        Some('\u{00D3}'),
        Some('\u{00D4}'),
        Some('\u{F8FF}'),
        Some('\u{00D2}'),
        Some('\u{00DA}'),
        Some('\u{00DB}'),
        Some('\u{00D9}'),
        Some('\u{0131}'),
        Some('\u{02C6}'),
        Some('\u{02DC}'),
        Some('\u{00AF}'),
        Some('\u{02D8}'),
        Some('\u{02D9}'),
        Some('\u{02DA}'),
        Some('\u{00B8}'),
        Some('\u{02DD}'),
        Some('\u{02DB}'),
        Some('\u{02C7}'),
    ];
    let mut encoding = [None; 256];
    let mut code = 32_u8;
    while code <= 126 {
        encoding[code as usize] = Some(code as char);
        code += 1;
    }
    let mut offset = 0_usize;
    while offset < HIGH.len() {
        encoding[0x80 + offset] = HIGH[offset];
        offset += 1;
    }
    encoding
}

const fn pdfdoc() -> [Option<char>; 256] {
    let mut encoding = [None; 256];
    let mut code = 0_u8;
    loop {
        encoding[code as usize] = crate::encoding::pdfdoc_character(code);
        if code == 255 {
            break;
        }
        code += 1;
    }
    encoding
}
