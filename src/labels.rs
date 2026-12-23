//! Page labels (§12.4.2): the catalog `/PageLabels` number tree.
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::document::Document;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// One page-label range written by [`MutableDocument::set_page_labels`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLabelRange {
    /// First page index this range applies to (zero-based).
    pub start: usize,
    /// `/S` style: `D`, `R`, `r`, `A`, or `a`; `None` leaves the number off.
    pub style: Option<String>,
    /// `/P` prefix text.
    pub prefix: Option<String>,
    /// `/St` first number in the range; defaults to 1.
    pub first: i64,
}

impl MutableDocument {
    /// Replace the catalog's `/PageLabels` number tree (§12.4.2).
    ///
    /// Ranges must be non-empty, have starts within the document and unique
    /// starts, use one of the five label styles when present, and start at a
    /// positive number. The tree is written into the overlay as one `/Nums`
    /// array sorted by start.
    pub fn set_page_labels(&mut self, ranges: &[PageLabelRange]) -> Result<()> {
        let pages = self.page_count()?;
        let tree = crate::page_label_write::page_labels_tree(pages, ranges)?;
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        catalog.insert("PageLabels", Object::Dictionary(tree));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }
}

const MAX_LABEL_TREE_DEPTH: usize = 64;
const MAX_LABEL_RULES: usize = 65_536;
pub(crate) const MAX_LABEL_PREFIX_BYTES: usize = 4096;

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
        let resolved = self.resolve_shallow(Some(labels))?.unwrap_or(Object::Null);
        let Object::Dictionary(tree) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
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
            let mut label = String::with_capacity(rule.prefix.len() + 8);
            label.push_str(&rule.prefix);
            if let Some(style) = &rule.style {
                let offset = i64::try_from(page.saturating_sub(rule.start)).unwrap_or(i64::MAX);
                let number = rule.first.saturating_add(offset);
                if number > 0 {
                    match style.as_slice() {
                        b"D" => crate::label_format::decimal_into(number, &mut label),
                        b"R" => roman_into(number, true, &mut label),
                        b"r" => roman_into(number, false, &mut label),
                        b"A" => letters_into(number, true, &mut label),
                        b"a" => letters_into(number, false, &mut label),
                        _ => crate::label_format::decimal_into(number, &mut label),
                    }
                }
            }
            out.push(label);
        }
        Ok(out)
    }

    /// The structured page-label ranges of the document (§12.4.2).
    ///
    /// One entry per number-tree rule sorted by start, with the `/S` style
    /// name, `/P` prefix and `/St` first number (default 1); an absent tree
    /// returns an empty vector.
    pub fn page_label_ranges(&self) -> Result<Vec<PageLabelRange>> {
        let catalog = self.catalog_dict()?;
        let Some(labels) = catalog.get(b"PageLabels") else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve_shallow(Some(labels))?.unwrap_or(Object::Null);
        let Object::Dictionary(tree) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/PageLabels is not a dictionary"));
        };
        let mut rules = Vec::new();
        let mut nodes = 0;
        self.label_rules(&tree, &mut rules, &mut nodes, 0)?;
        rules.sort_by_key(|rule| rule.start);
        Ok(rules
            .into_iter()
            .map(|rule| PageLabelRange {
                start: rule.start,
                style: rule
                    .style
                    .map(|style| String::from_utf8_lossy(&style).into_owned()),
                prefix: if rule.prefix.is_empty() {
                    None
                } else {
                    Some(rule.prefix)
                },
                first: rule.first,
            })
            .collect())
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
            if let Object::Array(items) = nums {
                if !items.len().is_multiple_of(2) {
                    return Err(Error::malformed(
                        "/PageLabels /Nums must have key/value pairs",
                    ));
                }
                if items.len() / 2 > MAX_LABEL_RULES.saturating_sub(*nodes) {
                    return Err(Error::TooMany {
                        what: "page label tree nodes",
                        limit: MAX_LABEL_RULES,
                    });
                }
            }
            let Some(resolved) = self.resolve_shallow(Some(nums))? else {
                return Ok(());
            };
            let Object::Array(items) = resolved else {
                return Err(Error::malformed("/PageLabels /Nums is not an array"));
            };
            if !items.len().is_multiple_of(2) {
                return Err(Error::malformed(
                    "/PageLabels /Nums must have key/value pairs",
                ));
            }
            let pairs = items.len() / 2;
            if pairs > MAX_LABEL_RULES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "page label tree nodes",
                    limit: MAX_LABEL_RULES,
                });
            }
            *nodes += pairs;
            for pair in items.chunks(2) {
                let Some(Object::Integer(index)) = self.resolve_shallow(pair.first())? else {
                    return Err(Error::malformed(
                        "a page label number tree key is not an integer",
                    ));
                };
                let Some(rule_dict) = pair.get(1) else {
                    return Err(Error::malformed(
                        "a page label number tree entry has no value",
                    ));
                };
                let resolved = self
                    .resolve_shallow(Some(rule_dict))?
                    .unwrap_or(Object::Null);
                let Object::Dictionary(rule) = resolved else {
                    return Err(Error::malformed(
                        "a page label number tree value is not a dictionary",
                    ));
                };
                let start = usize::try_from(index).map_err(|_| Error::malformed("label key"))?;
                let prefix = match rule.get(b"P") {
                    Some(value) => match self.resolve_shallow(Some(value))? {
                        Some(Object::String(string)) => {
                            let prefix = string.text_value();
                            if prefix.len() > MAX_LABEL_PREFIX_BYTES {
                                return Err(Error::TooMany {
                                    what: "a page label /P prefix",
                                    limit: MAX_LABEL_PREFIX_BYTES,
                                });
                            }
                            prefix
                        }
                        Some(Object::Null) | None => String::new(),
                        _ => return Err(Error::malformed("/PageLabels /P must be a string")),
                    },
                    None => String::new(),
                };
                let style = match rule.get(b"S") {
                    Some(value) => match self.resolve_shallow(Some(value))? {
                        Some(Object::Name(name)) => match name.as_slice() {
                            b"D" | b"R" | b"r" | b"A" | b"a" => Some(name),
                            _ => return Err(Error::malformed("/PageLabels /S style")),
                        },
                        Some(Object::Null) | None => None,
                        _ => return Err(Error::malformed("/PageLabels /S must be a name")),
                    },
                    None => None,
                };
                let first = match rule.get(b"St") {
                    Some(value) => match self.resolve_shallow(Some(value))? {
                        Some(Object::Integer(value)) if value >= 1 => value,
                        Some(Object::Null) | None => 1,
                        _ => {
                            return Err(Error::malformed(
                                "/PageLabels /St must be a positive integer",
                            ));
                        }
                    },
                    None => 1,
                };
                rules.push(Rule {
                    start,
                    prefix,
                    style,
                    first,
                });
            }
        }
        if let Some(kids) = node.get(b"Kids") {
            if let Object::Array(items) = kids
                && items.len() > MAX_LABEL_RULES.saturating_sub(*nodes)
            {
                return Err(Error::TooMany {
                    what: "page label tree nodes",
                    limit: MAX_LABEL_RULES,
                });
            }
            let Some(resolved) = self.resolve_shallow(Some(kids))? else {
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
                let resolved = self.resolve_shallow(Some(&kid))?.unwrap_or(Object::Null);
                if let Object::Dictionary(child) = resolved {
                    self.label_rules(&child, rules, nodes, depth + 1)?;
                }
            }
        }
        Ok(())
    }
}

fn roman_into(number: i64, upper: bool, out: &mut String) {
    if number > 3999 {
        let _ = write!(out, "{number}");
        return;
    }
    let mut n = number;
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
            if upper {
                out.push_str(symbol);
            } else {
                for character in symbol.chars() {
                    out.push(character.to_ascii_lowercase());
                }
            }
            n -= value;
        }
    }
}

#[cfg(test)]
fn roman(number: i64, upper: bool) -> String {
    let mut out = String::new();
    roman_into(number, upper, &mut out);
    out
}

fn letters_into(number: i64, upper: bool, out: &mut String) {
    if number <= 0 {
        return;
    }
    // 12.4.2: 1 is A, 26 is Z, 27 is AA, 28 is BB: the same letter repeated
    // once for each block of 26, not a base-26 expansion.
    let index = number - 1;
    let repeats = index / 26 + 1;
    let letter = b'a' + u8::try_from(index % 26).unwrap_or(0);
    if repeats > 32 {
        // Keep the label bounded, as Roman numbering does past 3999.
        let _ = write!(out, "{number}");
        return;
    }
    let character = if upper {
        letter.to_ascii_uppercase() as char
    } else {
        letter as char
    };
    for _ in 0..repeats {
        out.push(character);
    }
}

#[cfg(test)]
fn letters(number: i64, upper: bool) -> String {
    let mut out = String::new();
    letters_into(number, upper, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{letters, roman};
    use crate::{Document, MutableDocument, PageLabelRange};

    fn document(objects: &[&str]) -> Document {
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        Document::open(out).expect("opens")
    }

    #[test]
    fn page_label_rule_values_may_be_indirect() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 4 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /P 5 0 R /S 6 0 R /St 7 0 R >>",
            "(Pre-)",
            "/D",
            "4",
        ]);
        assert_eq!(
            document.page_labels().expect("labels"),
            vec!["Pre-4".to_owned()]
        );
    }

    #[test]
    fn page_label_ranges_are_capped() {
        let mut edit = MutableDocument::new(document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ]));
        let ranges = vec![
            PageLabelRange {
                start: 0,
                style: Some("D".to_owned()),
                prefix: None,
                first: 1,
            };
            4097
        ];
        assert!(matches!(
            edit.set_page_labels(&ranges),
            Err(crate::Error::TooMany { limit: 4096, .. })
        ));
    }

    #[test]
    fn page_label_malformed_rule_values_are_rejected() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 4 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /P 7 /S /D >>",
        ]);
        assert!(matches!(
            document.page_labels(),
            Err(crate::Error::Malformed { .. })
        ));
    }

    #[test]
    fn oversized_page_label_prefix_is_refused() {
        let page = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ]);
        let mut edit = MutableDocument::new(page);
        let range = PageLabelRange {
            start: 0,
            style: None,
            prefix: Some("x".repeat(4097)),
            first: 1,
        };
        assert!(matches!(
            edit.set_page_labels(&[range]),
            Err(crate::Error::TooMany { limit: 4096, .. })
        ));
    }

    #[test]
    fn roman_and_letter_styles_follow_the_clause() {
        assert_eq!(roman(1, true), "I");
        assert_eq!(roman(4, false), "iv");
        assert_eq!(roman(1999, true), "MCMXCIX");
        assert_eq!(letters(1, true), "A");
        assert_eq!(letters(26, true), "Z");
        assert_eq!(letters(27, true), "AA");
        assert_eq!(letters(28, true), "BB");
        assert_eq!(letters(28, false), "bb");
        assert_eq!(letters(52, true), "ZZ");
        assert_eq!(letters(53, false), "aaa");
        assert_eq!(letters(26 * 32 + 1, true), "833");
    }
}
