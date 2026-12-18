//! Type 1 `eexec` decryption and the StandardEncoding glyph-name table used by
//! `seac` accent composition (Adobe Type 1 Font Format §7.2, C.1).

/// The `eexec` section key (`t1disasm`, Adobe Type 1 Font Format §7.2).
const EEXEC_R: u16 = 55665;

/// `eexec`: a fixed-key cipher, with the first four decrypted bytes discarded.
pub(crate) fn eexec_decrypt(section: &[u8]) -> Vec<u8> {
    // The section is hex in a PFA and binary in a PFB. Hex is recognised by the
    // first non-space bytes all being hex digits.
    let mut start = 0;
    while start < section.len() && section[start].is_ascii_whitespace() {
        start += 1;
    }
    let hex = section[start..]
        .iter()
        .take(16)
        .all(|byte| byte.is_ascii_hexdigit());
    let bytes = if hex {
        let mut out = Vec::with_capacity(section.len() / 2);
        let mut high: Option<u8> = None;
        for &byte in &section[start..] {
            if !byte.is_ascii_hexdigit() {
                break;
            }
            let value = (byte as char).to_digit(16).unwrap_or(0) as u8;
            match high.take() {
                Some(first) => out.push((first << 4) | value),
                None => high = Some(value),
            }
        }
        out
    } else {
        // Binary: up to the `cleartomark` trailer when it is ASCII-visible, or the
        // whole rest of the stream.
        match find(&section[start..], b"cleartomark") {
            Some(at) => section[start..start + at].to_vec(),
            None => section[start..].to_vec(),
        }
    };
    let decrypted = crypt(&bytes, EEXEC_R);
    if decrypted.len() <= 4 {
        return Vec::new();
    }
    decrypted[4..].to_vec()
}

/// The Type 1 cipher: a fixed-key stream cipher over the bytes.
pub(crate) fn crypt(data: &[u8], mut key: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for &byte in data {
        let plain = byte ^ (key >> 8) as u8;
        out.push(plain);
        // The key steps on the **ciphertext** byte in both directions: encryption
        // XORs the plaintext with the current key byte, then advances from its
        // own output, and decryption repeats the same transition from the byte
        // it read. Stepping on the recovered plaintext instead only round-trips
        // a self-consistent encoder and turns real Type 1 programs into noise.
        key = (u16::from(byte).wrapping_add(key))
            .wrapping_mul(52845)
            .wrapping_add(22719);
    }
    out
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Adobe StandardEncoding's glyph name for a character code.
///
/// Covers the printable ASCII range and the accented Latin glyphs Type 1
/// `seac` compositions use; codes outside the table have no Standard name.
pub(crate) fn standard_name(code: u8) -> Option<&'static str> {
    let name = match code {
        b' ' => "space",
        b'!' => "exclam",
        b'"' => "quotedbl",
        b'#' => "numbersign",
        b'$' => "dollar",
        b'%' => "percent",
        b'&' => "ampersand",
        b'\'' => "quoteright",
        b'(' => "parenleft",
        b')' => "parenright",
        b'*' => "asterisk",
        b'+' => "plus",
        b',' => "comma",
        b'-' => "hyphen",
        b'.' => "period",
        b'/' => "slash",
        b'0'..=b'9' => return Some(DIGITS[usize::from(code - b'0')]),
        b':' => "colon",
        b';' => "semicolon",
        b'<' => "less",
        b'=' => "equal",
        b'>' => "greater",
        b'?' => "question",
        b'@' => "at",
        b'A'..=b'Z' => return Some(UPPER[usize::from(code - b'A')]),
        b'[' => "bracketleft",
        b'\\' => "backslash",
        b']' => "bracketright",
        b'^' => "asciicircum",
        b'_' => "underscore",
        b'`' => "quoteleft",
        b'a'..=b'z' => return Some(LOWER[usize::from(code - b'a')]),
        b'{' => "braceleft",
        b'|' => "bar",
        b'}' => "braceright",
        b'~' => "asciitilde",
        161 => "exclamdown",
        162 => "cent",
        163 => "sterling",
        164 => "fraction",
        165 => "yen",
        166 => "florin",
        167 => "section",
        168 => "currency",
        169 => "quotesingle",
        170 => "quotedblleft",
        171 => "guillemotleft",
        172 => "guilsinglleft",
        173 => "guilsinglright",
        174 => "fi",
        175 => "fl",
        177 => "endash",
        178 => "dagger",
        179 => "daggerdbl",
        180 => "periodcentered",
        182 => "paragraph",
        183 => "bullet",
        184 => "quotesinglbase",
        185 => "quotedblbase",
        186 => "quotedblright",
        187 => "guillemotright",
        188 => "ellipsis",
        189 => "perthousand",
        191 => "questiondown",
        193 => "grave",
        194 => "acute",
        195 => "circumflex",
        196 => "tilde",
        197 => "macron",
        198 => "breve",
        199 => "dotaccent",
        200 => "dieresis",
        202 => "ring",
        203 => "cedilla",
        205 => "hungarumlaut",
        206 => "ogonek",
        207 => "caron",
        208 => "emdash",
        225 => "AE",
        226 => "ordfeminine",
        227 => "Lslash",
        228 => "Oslash",
        229 => "OE",
        230 => "ordmasculine",
        232 => "ae",
        233 => "dotlessi",
        234 => "lslash",
        235 => "oslash",
        236 => "oe",
        237 => "germandbls",
        _ => return None,
    };
    Some(name)
}

const DIGITS: [&str; 10] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
const UPPER: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];
const LOWER: [&str; 26] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z",
];
