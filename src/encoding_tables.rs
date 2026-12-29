//! Static simple-font code → character tables.
//!
//! The base encodings are fixed: keeping them in `const` arrays lets
//! [`crate::encoding::Encoding`] clone them without allocating, and lets a
//! font without `/Differences` reuse the same table for every page.

/// `StandardEncoding` (§D.2): ASCII with the two quote glyphs in their Adobe
/// positions, plus the upper-half punctuation and accented letters of Table
/// D.2.
pub(crate) const STANDARD: [Option<char>; 256] = standard();

/// `WinAnsiEncoding`: Latin-1 with the `0x80..=0x9F` range replaced by the
/// Windows-1252 punctuation block, and `space`/`hyphen` repeated at `0xA0` and
/// `0xAD` (Annex D.2, Table D.2 note 5).
pub(crate) const WIN_ANSI: [Option<char>; 256] = win_ansi();

/// `MacRomanEncoding` (Annex D.2): ASCII keeps its characters (including the
/// straight apostrophe, unlike StandardEncoding's quoteright), and the upper
/// half is the PDF Mac Roman table, which differs from Mac OS Roman in two
/// documented places: `0xCA` is `space` and `0xDB` is `currency` (U+00A4).
pub(crate) const MAC_ROMAN: [Option<char>; 256] = mac_roman();

/// `MacExpertEncoding` (Annex D.4): the expert character set for Type 1
/// expert fonts — small caps, old-style figures, inferiors, superiors and
/// ligatures. The names are mapped through the Adobe Glyph List, whose
/// expert-only glyphs (for example `Asmall`) sit in the Private Use Area.
pub(crate) const MAC_EXPERT: [Option<char>; 256] = mac_expert();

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
    // Table D.2 upper half: punctuation, ligatures, and accented letters that
    // StandardEncoding places at non-Latin-1 codes.
    encoding[0xA1] = Some('\u{00A1}'); // exclamdown
    encoding[0xA2] = Some('\u{00A2}'); // cent
    encoding[0xA3] = Some('\u{00A3}'); // sterling
    encoding[0xA4] = Some('\u{2044}'); // fraction
    encoding[0xA5] = Some('\u{00A5}'); // yen
    encoding[0xA6] = Some('\u{0192}'); // florin
    encoding[0xA7] = Some('\u{00A7}'); // section
    encoding[0xA8] = Some('\u{00A4}'); // currency
    encoding[0xA9] = Some('\u{0027}'); // quotesingle
    encoding[0xAA] = Some('\u{201C}'); // quotedblleft
    encoding[0xAB] = Some('\u{00AB}'); // guillemotleft
    encoding[0xAC] = Some('\u{2039}'); // guilsinglleft
    encoding[0xAD] = Some('\u{203A}'); // guilsinglright
    encoding[0xAE] = Some('\u{FB01}'); // fi
    encoding[0xAF] = Some('\u{FB02}'); // fl
    encoding[0xB1] = Some('\u{2013}'); // endash
    encoding[0xB2] = Some('\u{2020}'); // dagger
    encoding[0xB3] = Some('\u{2021}'); // daggerdbl
    encoding[0xB4] = Some('\u{00B7}'); // periodcentered
    encoding[0xB6] = Some('\u{00B6}'); // paragraph
    encoding[0xB7] = Some('\u{2022}'); // bullet
    encoding[0xB8] = Some('\u{201A}'); // quotesinglbase
    encoding[0xB9] = Some('\u{201E}'); // quotedblbase
    encoding[0xBA] = Some('\u{201D}'); // quotedblright
    encoding[0xBB] = Some('\u{00BB}'); // guillemotright
    encoding[0xBC] = Some('\u{2026}'); // ellipsis
    encoding[0xBD] = Some('\u{2030}'); // perthousand
    encoding[0xBF] = Some('\u{00BF}'); // questiondown
    encoding[0xC1] = Some('\u{0060}'); // grave
    encoding[0xC2] = Some('\u{00B4}'); // acute
    encoding[0xC3] = Some('\u{02C6}'); // circumflex
    encoding[0xC4] = Some('\u{02DC}'); // tilde
    encoding[0xC5] = Some('\u{00AF}'); // macron
    encoding[0xC6] = Some('\u{02D8}'); // breve
    encoding[0xC7] = Some('\u{02D9}'); // dotaccent
    encoding[0xC8] = Some('\u{00A8}'); // dieresis
    encoding[0xCA] = Some('\u{02DA}'); // ring
    encoding[0xCB] = Some('\u{00B8}'); // cedilla
    encoding[0xCD] = Some('\u{02DD}'); // hungarumlaut
    encoding[0xCE] = Some('\u{02DB}'); // ogonek
    encoding[0xCF] = Some('\u{02C7}'); // caron
    encoding[0xD0] = Some('\u{2014}'); // emdash
    encoding[0xE1] = Some('\u{00C6}'); // AE
    encoding[0xE3] = Some('\u{00AA}'); // ordfeminine
    encoding[0xE8] = Some('\u{0141}'); // Lslash
    encoding[0xE9] = Some('\u{00D8}'); // Oslash
    encoding[0xEA] = Some('\u{0152}'); // OE
    encoding[0xEB] = Some('\u{00BA}'); // ordmasculine
    encoding[0xF1] = Some('\u{00E6}'); // ae
    encoding[0xF5] = Some('\u{0131}'); // dotlessi
    encoding[0xF8] = Some('\u{0142}'); // lslash
    encoding[0xF9] = Some('\u{00F8}'); // oslash
    encoding[0xFA] = Some('\u{0153}'); // oe
    encoding[0xFB] = Some('\u{00DF}'); // germandbls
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
            // PDF's WinAnsiEncoding repeats space at the Latin-1 no-break
            // space code and hyphen at the soft-hyphen code (Table D.2).
            0xA0 => Some('\u{0020}'),
            0xAD => Some('\u{002D}'),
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

const fn mac_expert() -> [Option<char>; 256] {
    let mut encoding = [None; 256];
    encoding[0x20] = Some('\u{0020}'); // space
    encoding[0x21] = Some('\u{F721}'); // exclamsmall
    encoding[0x22] = Some('\u{F6F8}'); // Hungarumlautsmall
    encoding[0x23] = Some('\u{F7A2}'); // centoldstyle
    encoding[0x24] = Some('\u{F724}'); // dollaroldstyle
    encoding[0x25] = Some('\u{F6E4}'); // dollarsuperior
    encoding[0x26] = Some('\u{F726}'); // ampersandsmall
    encoding[0x27] = Some('\u{F7B4}'); // Acutesmall
    encoding[0x28] = Some('\u{207D}'); // parenleftsuperior
    encoding[0x29] = Some('\u{207E}'); // parenrightsuperior
    encoding[0x2A] = Some('\u{2025}'); // twodotenleader
    encoding[0x2B] = Some('\u{2024}'); // onedotenleader
    encoding[0x2C] = Some('\u{002C}'); // comma
    encoding[0x2D] = Some('\u{002D}'); // hyphen
    encoding[0x2E] = Some('\u{002E}'); // period
    encoding[0x2F] = Some('\u{2044}'); // fraction
    encoding[0x30] = Some('\u{F730}'); // zerooldstyle
    encoding[0x31] = Some('\u{F731}'); // oneoldstyle
    encoding[0x32] = Some('\u{F732}'); // twooldstyle
    encoding[0x33] = Some('\u{F733}'); // threeoldstyle
    encoding[0x34] = Some('\u{F734}'); // fouroldstyle
    encoding[0x35] = Some('\u{F735}'); // fiveoldstyle
    encoding[0x36] = Some('\u{F736}'); // sixoldstyle
    encoding[0x37] = Some('\u{F737}'); // sevenoldstyle
    encoding[0x38] = Some('\u{F738}'); // eightoldstyle
    encoding[0x39] = Some('\u{F739}'); // nineoldstyle
    encoding[0x3A] = Some('\u{003A}'); // colon
    encoding[0x3B] = Some('\u{003B}'); // semicolon
    encoding[0x3D] = Some('\u{F6DE}'); // threequartersemdash
    encoding[0x3F] = Some('\u{F73F}'); // questionsmall
    encoding[0x44] = Some('\u{F7F0}'); // Ethsmall
    encoding[0x47] = Some('\u{00BC}'); // onequarter
    encoding[0x48] = Some('\u{00BD}'); // onehalf
    encoding[0x49] = Some('\u{00BE}'); // threequarters
    encoding[0x4A] = Some('\u{215B}'); // oneeighth
    encoding[0x4B] = Some('\u{215C}'); // threeeighths
    encoding[0x4C] = Some('\u{215D}'); // fiveeighths
    encoding[0x4D] = Some('\u{215E}'); // seveneighths
    encoding[0x4E] = Some('\u{2153}'); // onethird
    encoding[0x4F] = Some('\u{2154}'); // twothirds
    encoding[0x56] = Some('\u{FB00}'); // ff
    encoding[0x57] = Some('\u{FB01}'); // fi
    encoding[0x58] = Some('\u{FB02}'); // fl
    encoding[0x59] = Some('\u{FB03}'); // ffi
    encoding[0x5A] = Some('\u{FB04}'); // ffl
    encoding[0x5B] = Some('\u{208D}'); // parenleftinferior
    encoding[0x5D] = Some('\u{208E}'); // parenrightinferior
    encoding[0x5E] = Some('\u{F6F6}'); // Circumflexsmall
    encoding[0x5F] = Some('\u{F6E5}'); // hypheninferior
    encoding[0x60] = Some('\u{F760}'); // Gravesmall
    encoding[0x61] = Some('\u{F761}'); // Asmall
    encoding[0x62] = Some('\u{F762}'); // Bsmall
    encoding[0x63] = Some('\u{F763}'); // Csmall
    encoding[0x64] = Some('\u{F764}'); // Dsmall
    encoding[0x65] = Some('\u{F765}'); // Esmall
    encoding[0x66] = Some('\u{F766}'); // Fsmall
    encoding[0x67] = Some('\u{F767}'); // Gsmall
    encoding[0x68] = Some('\u{F768}'); // Hsmall
    encoding[0x69] = Some('\u{F769}'); // Ismall
    encoding[0x6A] = Some('\u{F76A}'); // Jsmall
    encoding[0x6B] = Some('\u{F76B}'); // Ksmall
    encoding[0x6C] = Some('\u{F76C}'); // Lsmall
    encoding[0x6D] = Some('\u{F76D}'); // Msmall
    encoding[0x6E] = Some('\u{F76E}'); // Nsmall
    encoding[0x6F] = Some('\u{F76F}'); // Osmall
    encoding[0x70] = Some('\u{F770}'); // Psmall
    encoding[0x71] = Some('\u{F771}'); // Qsmall
    encoding[0x72] = Some('\u{F772}'); // Rsmall
    encoding[0x73] = Some('\u{F773}'); // Ssmall
    encoding[0x74] = Some('\u{F774}'); // Tsmall
    encoding[0x75] = Some('\u{F775}'); // Usmall
    encoding[0x76] = Some('\u{F776}'); // Vsmall
    encoding[0x77] = Some('\u{F777}'); // Wsmall
    encoding[0x78] = Some('\u{F778}'); // Xsmall
    encoding[0x79] = Some('\u{F779}'); // Ysmall
    encoding[0x7A] = Some('\u{F77A}'); // Zsmall
    encoding[0x7B] = Some('\u{20A1}'); // colonmonetary
    encoding[0x7C] = Some('\u{F6DC}'); // onefitted
    encoding[0x7D] = Some('\u{F6DD}'); // rupiah
    encoding[0x7E] = Some('\u{F6FE}'); // Tildesmall
    encoding[0x81] = Some('\u{F6E9}'); // asuperior
    encoding[0x82] = Some('\u{F6E0}'); // centsuperior
    encoding[0x87] = Some('\u{F7E1}'); // Aacutesmall
    encoding[0x88] = Some('\u{F7E0}'); // Agravesmall
    encoding[0x89] = Some('\u{F7E2}'); // Acircumflexsmall
    encoding[0x8A] = Some('\u{F7E4}'); // Adieresissmall
    encoding[0x8B] = Some('\u{F7E3}'); // Atildesmall
    encoding[0x8C] = Some('\u{F7E5}'); // Aringsmall
    encoding[0x8D] = Some('\u{F7E7}'); // Ccedillasmall
    encoding[0x8E] = Some('\u{F7E9}'); // Eacutesmall
    encoding[0x8F] = Some('\u{F7E8}'); // Egravesmall
    encoding[0x90] = Some('\u{F7EA}'); // Ecircumflexsmall
    encoding[0x91] = Some('\u{F7EB}'); // Edieresissmall
    encoding[0x92] = Some('\u{F7ED}'); // Iacutesmall
    encoding[0x93] = Some('\u{F7EC}'); // Igravesmall
    encoding[0x94] = Some('\u{F7EE}'); // Icircumflexsmall
    encoding[0x95] = Some('\u{F7EF}'); // Idieresissmall
    encoding[0x96] = Some('\u{F7F1}'); // Ntildesmall
    encoding[0x97] = Some('\u{F7F3}'); // Oacutesmall
    encoding[0x98] = Some('\u{F7F2}'); // Ogravesmall
    encoding[0x99] = Some('\u{F7F4}'); // Ocircumflexsmall
    encoding[0x9A] = Some('\u{F7F6}'); // Odieresissmall
    encoding[0x9B] = Some('\u{F7F5}'); // Otildesmall
    encoding[0x9C] = Some('\u{F7FA}'); // Uacutesmall
    encoding[0x9D] = Some('\u{F7F9}'); // Ugravesmall
    encoding[0x9E] = Some('\u{F7FB}'); // Ucircumflexsmall
    encoding[0x9F] = Some('\u{F7FC}'); // Udieresissmall
    encoding[0xA1] = Some('\u{2078}'); // eightsuperior
    encoding[0xA2] = Some('\u{2084}'); // fourinferior
    encoding[0xA3] = Some('\u{2083}'); // threeinferior
    encoding[0xA4] = Some('\u{2086}'); // sixinferior
    encoding[0xA5] = Some('\u{2088}'); // eightinferior
    encoding[0xA6] = Some('\u{2087}'); // seveninferior
    encoding[0xA7] = Some('\u{F6FD}'); // Scaronsmall
    encoding[0xA9] = Some('\u{F6DF}'); // centinferior
    encoding[0xAA] = Some('\u{2082}'); // twoinferior
    encoding[0xAC] = Some('\u{F7A8}'); // Dieresissmall
    encoding[0xAE] = Some('\u{F6F5}'); // Caronsmall
    encoding[0xAF] = Some('\u{F6F0}'); // osuperior
    encoding[0xB0] = Some('\u{2085}'); // fiveinferior
    encoding[0xB2] = Some('\u{F6E1}'); // commainferior
    encoding[0xB3] = Some('\u{F6E7}'); // periodinferior
    encoding[0xB4] = Some('\u{F7FD}'); // Yacutesmall
    encoding[0xB6] = Some('\u{F6E3}'); // dollarinferior
    encoding[0xB9] = Some('\u{F7FE}'); // Thornsmall
    encoding[0xBB] = Some('\u{2089}'); // nineinferior
    encoding[0xBC] = Some('\u{2080}'); // zeroinferior
    encoding[0xBD] = Some('\u{F6FF}'); // Zcaronsmall
    encoding[0xBE] = Some('\u{F7E6}'); // AEsmall
    encoding[0xBF] = Some('\u{F7F8}'); // Oslashsmall
    encoding[0xC0] = Some('\u{F7BF}'); // questiondownsmall
    encoding[0xC1] = Some('\u{2081}'); // oneinferior
    encoding[0xC2] = Some('\u{F6F9}'); // Lslashsmall
    encoding[0xC9] = Some('\u{F7B8}'); // Cedillasmall
    encoding[0xCF] = Some('\u{F6FA}'); // OEsmall
    encoding[0xD0] = Some('\u{2012}'); // figuredash
    encoding[0xD1] = Some('\u{F6E6}'); // hyphensuperior
    encoding[0xD6] = Some('\u{F7A1}'); // exclamdownsmall
    encoding[0xD8] = Some('\u{F7FF}'); // Ydieresissmall
    encoding[0xDA] = Some('\u{00B9}'); // onesuperior
    encoding[0xDB] = Some('\u{00B2}'); // twosuperior
    encoding[0xDC] = Some('\u{00B3}'); // threesuperior
    encoding[0xDD] = Some('\u{2074}'); // foursuperior
    encoding[0xDE] = Some('\u{2075}'); // fivesuperior
    encoding[0xDF] = Some('\u{2076}'); // sixsuperior
    encoding[0xE0] = Some('\u{2077}'); // sevensuperior
    encoding[0xE1] = Some('\u{2079}'); // ninesuperior
    encoding[0xE2] = Some('\u{2070}'); // zerosuperior
    encoding[0xE4] = Some('\u{F6EC}'); // esuperior
    encoding[0xE5] = Some('\u{F6F1}'); // rsuperior
    encoding[0xE6] = Some('\u{F6F3}'); // tsuperior
    encoding[0xE9] = Some('\u{F6ED}'); // isuperior
    encoding[0xEA] = Some('\u{F6F2}'); // ssuperior
    encoding[0xEB] = Some('\u{F6EB}'); // dsuperior
    encoding[0xF1] = Some('\u{F6EE}'); // lsuperior
    encoding[0xF2] = Some('\u{F6FB}'); // Ogoneksmall
    encoding[0xF3] = Some('\u{F6F4}'); // Brevesmall
    encoding[0xF4] = Some('\u{F7AF}'); // Macronsmall
    encoding[0xF5] = Some('\u{F6EA}'); // bsuperior
    encoding[0xF6] = Some('\u{207F}'); // nsuperior
    encoding[0xF7] = Some('\u{F6EF}'); // msuperior
    encoding[0xF8] = Some('\u{F6E2}'); // commasuperior
    encoding[0xF9] = Some('\u{F6E8}'); // periodsuperior
    encoding[0xFA] = Some('\u{F6F7}'); // Dotaccentsmall
    encoding[0xFB] = Some('\u{F6FC}'); // Ringsmall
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
