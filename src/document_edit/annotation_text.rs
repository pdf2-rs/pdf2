//! Text wrapping for generated annotation appearances.

use alloc::string::String;
use alloc::vec::Vec;

/// Wrap text to `max_chars` characters, preserving explicit newlines (`\r`,
/// `\n` and `\r\n`) and splitting a word only when it cannot fit on a line of
/// its own.
pub(super) fn wrap_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if max_chars == 0 {
        return lines;
    }
    let mut rest = text;
    loop {
        let (paragraph, next) = match rest.find(['\r', '\n']) {
            Some(index) => {
                let next = if rest[index..].starts_with("\r\n") {
                    &rest[index + 2..]
                } else {
                    &rest[index + 1..]
                };
                (&rest[..index], Some(next))
            }
            None => (rest, None),
        };
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let separator = usize::from(!current.is_empty());
            let need = current.chars().count() + separator + word.chars().count();
            if need <= max_chars {
                if separator == 1 {
                    current.push(' ');
                }
                current.push_str(word);
                continue;
            }
            if !current.is_empty() {
                lines.push(core::mem::take(&mut current));
            }
            let mut count = 0;
            for character in word.chars() {
                if count == max_chars {
                    lines.push(core::mem::take(&mut current));
                    count = 0;
                }
                current.push(character);
                count += 1;
            }
        }
        lines.push(current);
        match next {
            Some(next) => rest = next,
            None => break,
        }
    }
    lines
}
