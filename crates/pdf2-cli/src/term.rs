//! Terminal-safe rendering of PDF-controlled text.
//!
//! PDF strings are arbitrary bytes, so a title, outline, annotation, extracted
//! text, content stream or check finding can carry ANSI CSI/OSC escape
//! sequences. Printing them raw lets a crafted document clear the screen,
//! recolor the prompt, move the cursor or, in terminals that implement it,
//! write the clipboard (CWE-150, improper neutralization of escape/meta/control
//! sequences). Human-readable output therefore passes PDF-derived text through
//! [`term_safe`]; JSON output is untouched because [`json::string`] escapes
//! control characters itself.
//!
//! [`json::string`]: crate::json::string

use std::fmt;

/// Render `text` for a terminal: `\n`, `\t` and `\r` pass through, every other
/// C0 control (U+0000–U+001F), DEL (U+007F) and C1 control (U+0080–U+009F) is
/// dropped. Dropping ESC in particular means no CSI or OSC sequence survives.
pub fn term_safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\n' | '\t' | '\r' => out.push(character),
            '\u{00}'..='\u{1f}' | '\u{7f}' | '\u{80}'..='\u{9f}' => {}
            character => out.push(character),
        }
    }
    out
}

/// A [`fmt::Display`] wrapper that renders PDF-controlled text through
/// [`term_safe`], for `println!`/`writeln!` format strings:
///
/// ```ignore
/// println!("title: {}", term::safe(&title));
/// ```
pub struct Safe<'a>(pub &'a str);

impl fmt::Display for Safe<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&term_safe(self.0))
    }
}

/// Wrap `text` so a `println!`/`writeln!` format argument is terminal-safe.
pub fn safe(text: &str) -> Safe<'_> {
    Safe(text)
}

#[cfg(test)]
mod tests {
    use super::{safe, term_safe};

    #[test]
    fn escape_sequences_are_neutralized() {
        assert_eq!(term_safe("\u{1b}[2J\u{1b}[31mred"), "[2J[31mred");
        assert_eq!(term_safe("\u{1b}]0;title\u{07}"), "]0;title");
        assert_eq!(term_safe("bell\u{07}back\u{08}space"), "bellbackspace");
        assert_eq!(term_safe("del\u{7f}"), "del");
        assert_eq!(term_safe("c1\u{85}nel\u{9b}csi"), "c1nelcsi");
    }

    #[test]
    fn whitespace_and_printable_text_pass_through() {
        assert_eq!(
            term_safe("line one\nline two\ttabbed\rreturn"),
            "line one\nline two\ttabbed\rreturn"
        );
        assert_eq!(
            term_safe("caf\u{e9} \u{4e2d}\u{6587}"),
            "caf\u{e9} \u{4e2d}\u{6587}"
        );
        assert_eq!(term_safe(""), "");
    }

    #[test]
    fn safe_displays_through_term_safe() {
        assert_eq!(
            format!("title: {}", safe("\u{1b}[2Jtitle")),
            "title: [2Jtitle"
        );
        assert_eq!(format!("{}", safe("plain\n")), "plain\n");
    }
}
