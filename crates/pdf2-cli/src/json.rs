//! The smallest JSON writer that produces valid output for this CLI.
//!
//! Output is hand-written rather than pulled from a crate: the command has no
//! dependencies, and strings from a PDF need careful escaping anyway.

/// A JSON string literal, with quotes, backslashes and control characters
/// escaped. Valid UTF-8 is passed through unchanged.
pub fn string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            character if (character as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

/// Write a JSON string literal directly to `out`.
pub fn write_string(out: &mut impl std::io::Write, value: &str) {
    let _ = out.write_all(b"\"");
    for character in value.chars() {
        match character {
            '"' => {
                let _ = out.write_all(b"\\\"");
            }
            '\\' => {
                let _ = out.write_all(b"\\\\");
            }
            '\n' => {
                let _ = out.write_all(b"\\n");
            }
            '\r' => {
                let _ = out.write_all(b"\\r");
            }
            '\t' => {
                let _ = out.write_all(b"\\t");
            }
            '\u{08}' => {
                let _ = out.write_all(b"\\b");
            }
            '\u{0c}' => {
                let _ = out.write_all(b"\\f");
            }
            character if (character as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", character as u32);
            }
            character => {
                let _ = write!(out, "{character}");
            }
        }
    }
    let _ = out.write_all(b"\"");
}

/// Write a JSON string literal or `null` directly to `out`.
pub fn write_string_option(out: &mut impl std::io::Write, value: Option<&str>) {
    if let Some(value) = value {
        write_string(out, value);
    } else {
        let _ = out.write_all(b"null");
    }
}

/// Write a JSON number directly to `out`, or `null` when absent/non-finite.
pub fn write_number(out: &mut impl std::io::Write, value: Option<f64>) {
    let _ = match value {
        Some(value) if value.is_finite() => write!(out, "{value}"),
        _ => out.write_all(b"null"),
    };
}

/// Write a JSON array of four numbers directly to `out`.
pub fn write_numbers(out: &mut impl std::io::Write, values: Option<[f64; 4]>) {
    let _ = match values {
        Some(values) => {
            let _ = out.write_all(b"[");
            write_number(out, Some(values[0]));
            for value in &values[1..] {
                let _ = out.write_all(b", ");
                write_number(out, Some(*value));
            }
            out.write_all(b"]")
        }
        None => out.write_all(b"null"),
    };
}

/// A JSON number, or `null` when absent.
pub fn number(value: Option<f64>) -> String {
    match value {
        Some(value) if value.is_finite() => format!("{value}"),
        _ => "null".to_owned(),
    }
}

/// A JSON array of numbers, or `null` when absent.
pub fn numbers(values: Option<[f64; 4]>) -> String {
    match values {
        Some(values) => format!(
            "[{}, {}, {}, {}]",
            number(Some(values[0])),
            number(Some(values[1])),
            number(Some(values[2])),
            number(Some(values[3]))
        ),
        None => "null".to_owned(),
    }
}

fn write_box(out: &mut impl std::io::Write, rect: Option<[f64; 4]>) {
    let _ = match rect {
        Some([x0, y0, x1, y1]) => write!(out, "{x0} {y0} {x1} {y1}"),
        None => write!(out, "none"),
    };
}

/// Write one page's five boxes as one text line.
pub fn write_page_boxes(
    out: &mut impl std::io::Write,
    page: usize,
    [media, crop, trim, bleed, art]: [Option<[f64; 4]>; 5],
) {
    let _ = write!(out, "page {page}: media ");
    write_box(out, media);
    let _ = write!(out, " crop ");
    write_box(out, crop);
    let _ = write!(out, " trim ");
    write_box(out, trim);
    let _ = write!(out, " bleed ");
    write_box(out, bleed);
    let _ = write!(out, " art ");
    write_box(out, art);
    let _ = writeln!(out);
}

/// A buffered handle to stdout for commands that print many lines.
pub fn buffer_stdout() -> std::io::BufWriter<std::io::StdoutLock<'static>> {
    let stdout = std::io::stdout();
    std::io::BufWriter::new(stdout.lock())
}

/// Print one `page N: label` line per label through a buffered stdout.
pub fn print_labels(labels: &[String]) {
    use std::io::{BufWriter, Write};
    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    for (index, label) in labels.iter().enumerate() {
        let _ = writeln!(out, "page {}: {}", index + 1, crate::term::safe(label));
    }
}

#[cfg(test)]
mod tests {
    use super::{number, numbers, string, write_numbers, write_string};

    #[test]
    fn strings_are_escaped() {
        assert_eq!(string("plain"), "\"plain\"");
        assert_eq!(string("a\"b"), "\"a\\\"b\"");
        assert_eq!(string("back\\slash"), "\"back\\\\slash\"");
        assert_eq!(string("line\nbreak"), "\"line\\nbreak\"");
        assert_eq!(string("tab\there"), "\"tab\\there\"");
        assert_eq!(string("bell\u{07}"), "\"bell\\u0007\"");
        assert_eq!(string("caf\u{e9}"), "\"caf\u{e9}\"");
        assert_eq!(string(""), "\"\"");
        for value in [
            "",
            "plain",
            "a\"b",
            "back\\slash",
            "line\nbreak",
            "caf\u{e9}",
        ] {
            let mut written = Vec::new();
            write_string(&mut written, value);
            assert_eq!(written, string(value).as_bytes());
        }
    }

    #[test]
    fn numbers_keep_their_value_and_null_stays_null() {
        assert_eq!(number(Some(612.0)), "612");
        assert_eq!(number(Some(0.5)), "0.5");
        assert_eq!(number(None), "null");
        assert_eq!(numbers(Some([0.0, 0.0, 612.0, 792.0])), "[0, 0, 612, 792]");
        assert_eq!(numbers(None), "null");
        for value in [Some([0.0, 0.0, 612.0, 792.0]), None] {
            let mut written = Vec::new();
            write_numbers(&mut written, value);
            assert_eq!(written, numbers(value).as_bytes());
        }
    }
}
