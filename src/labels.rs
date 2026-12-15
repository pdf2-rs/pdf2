//! Page labels (§12.4.2): the catalog's `/PageLabels` number tree.
//!
//! Each rule applies from a page index onward: a style (`D` decimal, `R`/`r`
//! upper/lower roman, `A`/`a` upper/lower letters, or none), a prefix string
//! and a starting number (`/St`, default 1). The returned vector has one label
//! per page in document order.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_LABEL_TREE_DEPTH: usize = 64;
const MAX_LABEL_RULES: usize = 65_536;

struct Rule {
    start: usize,
    prefix: String,
    style: Option<Vec<u8>>,
    first: i64,
}

impl Document {
    /// The page labels of the document (§12.4.2), one string per page.
    ///
    /// An empty vector when the document has no `/PageLabels`; a number tree
    /// is bounded in depth and total rules like the other walks.
    pub fn page_labels(&self) -> Result<Vec<String>> {
        let catalog = self.catalog_dict()?;
        let Some(labels) = catalog.get(b"PageLabels") else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve(Some(labels))?.unwrap_or(Object::Null);
        let Object::Dictionary(tree) = resolved else {
            return Err(Error::malformed("/PageLabels is not a dictionary"));
        };
        let mut rules = Vec::new();
        let mut nodes = 0;
        self.label_rules(&tree, &mut rules, &mut nodes, 0)?;
        rules.sort_by_key(|rule| rule.start);
        let pages = self.page_count()?;
        let mut out = Vec::with_capacity(pages);
        let mut active: Option<&Rule> = None;
        let mut next_rule = 0;
        for page in 0..pages {
            while next_rule < rules.len() && rules[next_rule].start <= page {
                active = Some(&rules[next_rule]);
                next_rule += 1;
            }
            let Some(rule) = active else {
                out.push(String::new());
                continue;
            };
            let mut label = rule.prefix.clone();
            if let Some(style) = &rule.style {
                let offset = i64::try_from(page.saturating_sub(rule.start)).unwrap_or(i64::MAX);
                let number = rule.first.saturating_add(offset);
                if number > 0 {
                    match style.as_slice() {
                        b"D" => label.push_str(&format!("{number}")),
                        b"R" => label.push_str(&roman(number, true)),
                        b"r" => label.push_str(&roman(number, false)),
                        b"A" => label.push_str(&letters(number, true)),
                        b"a" => label.push_str(&letters(number, false)),
                        _ => label.push_str(&format!("{number}")),
                    }
                }
            }
            out.push(label);
        }
        Ok(out)
    }

    fn label_rules(
        &self,
        node: &Dictionary,
        rules: &mut Vec<Rule>,
        nodes: &mut usize,
        depth: usize,
    ) -> Result<()> {
        if depth > MAX_LABEL_TREE_DEPTH {
            return Err(Error::malformed("a page label tree is nested too deeply"));
        }
        *nodes += 1;
        if *nodes > MAX_LABEL_RULES {
            return Err(Error::TooMany {
                what: "page label tree nodes",
                limit: MAX_LABEL_RULES,
            });
        }
        if let Some(nums) = node.get(b"Nums") {
            let Some(resolved) = self.resolve(Some(nums))? else {
                return Ok(());
            };
            let Object::Array(items) = resolved else {
                return Err(Error::malformed("/PageLabels /Nums is not an array"));
            };
            let pairs = items.len() / 2;
            if pairs > MAX_LABEL_RULES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "page label tree nodes",
                    limit: MAX_LABEL_RULES,
                });
            }
            *nodes += pairs;
            for pair in items.chunks(2) {
                let Some(Object::Integer(index)) = pair.first() else {
                    return Err(Error::malformed(
                        "a page label number tree key is not an integer",
                    ));
                };
                let Some(rule_dict) = pair.get(1) else {
                    return Err(Error::malformed(
                        "a page label number tree entry has no value",
                    ));
                };
                let resolved = self.resolve(Some(rule_dict))?.unwrap_or(Object::Null);
                let Object::Dictionary(rule) = resolved else {
                    return Err(Error::malformed(
                        "a page label number tree value is not a dictionary",
                    ));
                };
                let Ok(start) = usize::try_from(*index) else {
                    continue;
                };
                let prefix = rule
                    .get(b"P")
                    .and_then(Object::as_string)
                    .map(|string| string.text_value())
                    .unwrap_or_default();
                let style = rule.get(b"S").and_then(Object::as_name).map(<[u8]>::to_vec);
                let first = rule
                    .get(b"St")
                    .and_then(Object::as_integer)
                    .filter(|value| *value >= 1)
                    .unwrap_or(1);
                rules.push(Rule {
                    start,
                    prefix,
                    style,
                    first,
                });
            }
        }
        if let Some(kids) = node.get(b"Kids") {
            let Some(resolved) = self.resolve(Some(kids))? else {
                return Ok(());
            };
            let Object::Array(kids) = resolved else {
                return Err(Error::malformed("/PageLabels /Kids is not an array"));
            };
            if kids.len() > MAX_LABEL_RULES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "page label tree nodes",
                    limit: MAX_LABEL_RULES,
                });
            }
            for kid in kids {
                let resolved = self.resolve(Some(&kid))?.unwrap_or(Object::Null);
                if let Object::Dictionary(child) = resolved {
                    self.label_rules(&child, rules, nodes, depth + 1)?;
                }
            }
        }
        Ok(())
    }
}

fn roman(number: i64, upper: bool) -> String {
    if number > 3999 {
        return format!("{number}");
    }
    let mut n = number;
    let mut out = String::new();
    for (value, symbol) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= value {
            out.push_str(symbol);
            n -= value;
        }
    }
    if upper { out } else { out.to_lowercase() }
}

fn letters(number: i64, upper: bool) -> String {
    let mut n = number;
    let mut bytes = Vec::new();
    while n > 0 {
        n -= 1;
        bytes.push(b'a' + u8::try_from(n % 26).unwrap_or(0));
        n /= 26;
    }
    bytes.reverse();
    let mut out = String::from_utf8_lossy(&bytes).into_owned();
    if upper {
        out = out.to_uppercase();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{letters, roman};

    #[test]
    fn roman_and_letter_styles_follow_the_clause() {
        assert_eq!(roman(1, true), "I");
        assert_eq!(roman(4, false), "iv");
        assert_eq!(roman(1999, true), "MCMXCIX");
        assert_eq!(letters(1, true), "A");
        assert_eq!(letters(26, true), "Z");
        assert_eq!(letters(27, true), "AA");
        assert_eq!(letters(28, false), "ab");
    }
}
