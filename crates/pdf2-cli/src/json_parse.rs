//! Minimal JSON reader for CLI editing inputs.
//!
//! The binary has no third-party dependencies, so this hand-written parser
//! covers RFC 8259 values with a bounded nesting depth. A malformed document
//! names the byte offset it failed at instead of panicking.

/// A parsed JSON value. Object members stay in source order so callers can
/// reject duplicate and unknown fields with a useful message.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A finite number.
    Number(f64),
    /// A decoded string.
    String(String),
    /// An array of values.
    Array(Vec<Value>),
    /// An object, as `(key, value)` pairs in source order.
    Object(Vec<(String, Value)>),
}

/// Nesting deeper than this is refused, so hostile input cannot exhaust the
/// stack.
const MAX_DEPTH: usize = 128;

/// Inputs larger than this are refused before parsing, so an authoring file
/// cannot force an unbounded read and token scan.
pub(crate) const MAX_INPUT_BYTES: usize = 16 << 20;

/// Read one authoring JSON file, stopping after [`MAX_INPUT_BYTES`] plus one
/// byte instead of loading an unbounded file first. Both a regular file larger
/// than the cap and an endless stream (a pipe or device) are refused without
/// reading past the limit.
pub(crate) fn read_bounded(path: &std::path::Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(format!("input exceeds {MAX_INPUT_BYTES} bytes"));
    }
    Ok(bytes)
}

/// Most values one input may contain, including containers. The ceiling is
/// above the library's 65,536-bookmark outline limit (bookmarks contribute
/// several JSON values each) while still bounding allocation from tiny tokens.
const MAX_NODES: usize = 262_144;

/// Parse one complete JSON value from `bytes`.
pub fn parse(bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "valid JSON expected: input exceeds {MAX_INPUT_BYTES} bytes"
        ));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "not valid UTF-8".to_owned())?;
    let mut parser = Parser {
        bytes: text.as_bytes(),
        at: 0,
        nodes: 0,
    };
    parser.skip_space();
    let value = parser.value(0)?;
    parser.skip_space();
    if parser.at != parser.bytes.len() {
        return Err(parser.error("unexpected trailing content"));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
    nodes: usize,
}

impl Parser<'_> {
    fn error(&self, message: &str) -> String {
        format!("valid JSON expected at byte {}: {message}", self.at)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    fn literal(&mut self, word: &[u8], value: Value) -> Result<Value, String> {
        if self.bytes.get(self.at..self.at + word.len()) == Some(word) {
            self.at += word.len();
            Ok(value)
        } else {
            Err(self.error("unexpected token"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err(self.error("nesting is too deep"));
        }
        if self.nodes >= MAX_NODES {
            return Err(self.error("too many values"));
        }
        self.nodes += 1;
        match self.peek() {
            Some(b'n') => self.literal(b"null", Value::Null),
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'"') => Ok(Value::String(self.string()?)),
            Some(b'[') => self.array(depth),
            Some(b'{') => self.object(depth),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(self.error("unexpected character")),
            None => Err(self.error("unexpected end of input")),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut items = Vec::new();
        self.skip_space();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Value::Array(items));
        }
        loop {
            self.skip_space();
            items.push(self.value(depth + 1)?);
            self.skip_space();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(Value::Array(items));
                }
                Some(_) => return Err(self.error("expected `,` or `]`")),
                None => return Err(self.error("unterminated array")),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut fields = Vec::new();
        self.skip_space();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Value::Object(fields));
        }
        loop {
            self.skip_space();
            if self.peek() != Some(b'"') {
                return Err(self.error("expected a string key"));
            }
            let key = self.string()?;
            self.skip_space();
            if self.peek() != Some(b':') {
                return Err(self.error("expected `:`"));
            }
            self.at += 1;
            self.skip_space();
            let value = self.value(depth + 1)?;
            fields.push((key, value));
            self.skip_space();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Value::Object(fields));
                }
                Some(_) => return Err(self.error("expected `,` or `}`")),
                None => return Err(self.error("unterminated object")),
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(self.error("unterminated string"));
            };
            match byte {
                b'"' => {
                    self.at += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.at += 1;
                    self.escape(&mut out)?;
                }
                0x00..=0x1f => return Err(self.error("control character in string")),
                _ => {
                    let start = self.at;
                    while matches!(
                        self.peek(),
                        Some(byte) if byte != b'"' && byte != b'\\' && byte >= 0x20
                    ) {
                        self.at += 1;
                    }
                    let chunk = std::str::from_utf8(&self.bytes[start..self.at])
                        .map_err(|_| self.error("invalid UTF-8"))?;
                    out.push_str(chunk);
                }
            }
        }
    }

    fn escape(&mut self, out: &mut String) -> Result<(), String> {
        let Some(byte) = self.peek() else {
            return Err(self.error("unterminated escape"));
        };
        self.at += 1;
        match byte {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\u{08}'),
            b'f' => out.push('\u{0c}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                let unit = self.hex4()?;
                let code = if (0xd800..=0xdbff).contains(&unit) {
                    if self.peek() != Some(b'\\') || self.bytes.get(self.at + 1) != Some(&b'u') {
                        return Err(self.error("lone high surrogate"));
                    }
                    self.at += 2;
                    let low = self.hex4()?;
                    if !(0xdc00..=0xdfff).contains(&low) {
                        return Err(self.error("invalid low surrogate"));
                    }
                    0x10000 + (((u32::from(unit) - 0xd800) << 10) | (u32::from(low) - 0xdc00))
                } else if (0xdc00..=0xdfff).contains(&unit) {
                    return Err(self.error("lone low surrogate"));
                } else {
                    u32::from(unit)
                };
                let character =
                    char::from_u32(code).ok_or_else(|| self.error("invalid Unicode escape"))?;
                out.push(character);
            }
            _ => return Err(self.error("unknown escape")),
        }
        Ok(())
    }

    fn hex4(&mut self) -> Result<u16, String> {
        let mut value = 0_u16;
        for _ in 0..4 {
            let Some(byte) = self.peek() else {
                return Err(self.error("truncated Unicode escape"));
            };
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return Err(self.error("invalid Unicode escape")),
            };
            value = (value << 4) | u16::from(digit);
            self.at += 1;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => self.at += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.at += 1;
                }
            }
            _ => return Err(self.error("invalid number")),
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            let digits = self.at;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
            if self.at == digits {
                return Err(self.error("invalid number"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            let digits = self.at;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
            if self.at == digits {
                return Err(self.error("invalid number"));
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.at])
            .map_err(|_| self.error("invalid number"))?;
        let value: f64 = text.parse().map_err(|_| self.error("invalid number"))?;
        if !value.is_finite() {
            return Err(self.error("number is out of range"));
        }
        Ok(Value::Number(value))
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_DEPTH, MAX_INPUT_BYTES, MAX_NODES, Value, parse};

    #[test]
    fn parses_nested_values_escapes_and_surrogates() {
        let value =
            parse(br#"{"a":[1,-2.5,1e2,true,false,null,"x\n\"\\\/\u00e9\ud83d\ude00"],"b":{}}"#)
                .expect("valid JSON");
        let Value::Object(fields) = value else {
            panic!("expected object");
        };
        assert_eq!(fields[0].0, "a");
        let Value::Array(items) = &fields[0].1 else {
            panic!("expected array");
        };
        assert_eq!(items[0], Value::Number(1.0));
        assert_eq!(items[1], Value::Number(-2.5));
        assert_eq!(items[2], Value::Number(100.0));
        assert_eq!(items[6], Value::String("x\n\"\\/\u{e9}\u{1f600}".into()));
    }

    #[test]
    fn rejects_malformed_input_with_a_positioned_message() {
        for input in [
            b"".as_slice(),
            b"{",
            b"[1,]",
            b"{\"a\":}",
            b"\"\\ud800\"",
            b"01",
            b"true false",
            b"\"\x01\"",
        ] {
            let error = parse(input).expect_err("must fail");
            assert!(error.contains("byte"), "{error}");
        }
    }

    #[test]
    fn rejects_oversized_value_trees_and_inputs() {
        let mut many = String::from("[");
        for index in 0..MAX_NODES {
            if index > 0 {
                many.push(',');
            }
            many.push('0');
        }
        many.push(']');
        let error = parse(many.as_bytes()).expect_err("oversized tree must fail");
        assert!(error.contains("too many values"), "{error}");

        let deep = format!(
            "{}0{}",
            "[".repeat(MAX_DEPTH + 1),
            "]".repeat(MAX_DEPTH + 1)
        );
        let error = parse(deep.as_bytes()).expect_err("deep tree must fail");
        assert!(error.contains("nesting is too deep"), "{error}");

        let oversized = vec![b' '; MAX_INPUT_BYTES + 1];
        let error = parse(&oversized).expect_err("oversized input must fail");
        assert!(error.contains("exceeds"), "{error}");
    }
}
