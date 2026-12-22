//! PDF/A implementation limits: `q`/`Q` nesting (ISO 19005-1 §6.1.12,
//! ISO 19005-2/3 §6.1.13) and page boundary dimensions
//! (ISO 19005-2/3 §6.1.13).
//!
//! Content scanning is bounded by a token budget and follows Form XObject
//! resources with a visited-object set and depth cap. Page boxes are read
//! through the library's effective box resolution.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Rect, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_Q_NESTING: usize = 28;
const MIN_PAGE_SIDE: f64 = 3.0;
const MAX_PAGE_SIDE: f64 = 14_400.0;
const MAX_CONTENT_TOKENS: usize = 1_000_000;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        _ => "PDF/A-3",
    }
}

fn clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.1.12" } else { "6.1.13" }
}

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn check_content_depth(content: &[u8], findings: &mut Vec<Finding>, part: &[u8], where_: &str) {
    let mut parser = Parser::new(content);
    let mut depth = 0_usize;
    let mut tokens = 0_usize;
    let mut reported = false;
    loop {
        if tokens >= MAX_CONTENT_TOKENS {
            break;
        }
        tokens += 1;
        let Ok(token) = parser.next_token() else {
            break;
        };
        match token {
            Token::Eof => break,
            Token::Keyword(keyword) => match keyword.as_slice() {
                b"BI" => {
                    if !crate::inspect_inline::skip_inline_image(&mut parser) {
                        break;
                    }
                }
                b"q" => {
                    depth += 1;
                    if depth > MAX_Q_NESTING && !reported {
                        reported = true;
                        findings.push(Finding {
                            check: "pdfa-limits",
                            clause: clause(part),
                            detail: format!(
                                "{where_} nests q/Q operators {depth} levels deep; {} limits graphics-state nesting to {MAX_Q_NESTING}",
                                label(part)
                            ),
                        });
                    }
                }
                b"Q" => depth = depth.saturating_sub(1),
                _ => {}
            },
            _ => {}
        }
    }
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        let Some(xobjects) = resources
            .get(b"XObject")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        for (name, value) in xobjects.iter() {
            if self.budget == 0 {
                break;
            }
            if let Object::Reference(id) = value
                && !self.seen_xobjects.insert(*id)
            {
                continue;
            }
            let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                continue;
            };
            let subtype = stream
                .dict()
                .get(b"Subtype")
                .and_then(|value| resolve_name(self.document, value));
            if subtype.as_deref() != Some(b"Form") {
                continue;
            }
            if let Ok(content) = self.document.decode_stream(&stream) {
                check_content_depth(
                    &content,
                    &mut self.findings,
                    self.part,
                    &format!("Form XObject /{}", String::from_utf8_lossy(name)),
                );
            }
            if let Some(child) = stream
                .dict()
                .get(b"Resources")
                .and_then(|value| resolve_dict(self.document, value))
            {
                self.resources(&child, depth + 1);
            }
        }
    }
}

fn check_box(
    findings: &mut Vec<Finding>,
    part: &[u8],
    index: usize,
    name: &str,
    rect: Option<Rect>,
) {
    let Some(rect) = rect else {
        return;
    };
    let width = (rect.x1 - rect.x0).abs();
    let height = (rect.y1 - rect.y0).abs();
    if width < MIN_PAGE_SIDE
        || width > MAX_PAGE_SIDE
        || height < MIN_PAGE_SIDE
        || height > MAX_PAGE_SIDE
    {
        findings.push(Finding {
            check: "pdfa-limits",
            clause: clause(part),
            detail: format!(
                "page {index} {name} is {width:.1}x{height:.1} units; {} requires page boundaries between {MIN_PAGE_SIDE:.0} and {MAX_PAGE_SIDE:.0} units",
                label(part)
            ),
        });
    }
}

/// Run the implementation-limits clauses for the PDF/A part named by `part`.
pub(crate) fn limits_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"4" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        if let Ok(content) = document.page_content(page) {
            check_content_depth(&content, &mut findings, part, &format!("page {index}"));
        }
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
        if part != b"1"
            && let Ok(boxes) = document.page_boxes(page)
        {
            check_box(&mut findings, part, index, "/MediaBox", boxes.media_box);
            check_box(&mut findings, part, index, "/CropBox", boxes.crop_box);
            check_box(&mut findings, part, index, "/TrimBox", boxes.trim_box);
            check_box(&mut findings, part, index, "/BleedBox", boxes.bleed_box);
            check_box(&mut findings, part, index, "/ArtBox", boxes.art_box);
        }
    }
    findings.extend(walker.findings);
    findings
}
