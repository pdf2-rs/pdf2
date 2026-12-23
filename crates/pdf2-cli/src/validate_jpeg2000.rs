//! PDF/A JPEG2000 image clauses (ISO 19005-2/3 §6.2.8.3; ISO 19005-4
//! §6.2.7.3).
//!
//! Images filtered by `/JPXDecode` are inspected by parsing their JP2 box
//! header or raw JPEG2000 codestream: colour-channel count, colour-space
//! specification method and APPROX field, enumerated CIEJab, and bit depth.
//! The resource walk is bounded by a visited-object set, depth cap and budget.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_BOXES: usize = 256;
const MAX_COMPONENTS: usize = 256;

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.2.7.3" } else { "6.2.8.3" }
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

#[derive(Default)]
struct Colr {
    method: u8,
    approx: u8,
    enum_cs: Option<u32>,
}

#[derive(Default)]
struct Info {
    channels: Option<u32>,
    ihdr_depth: Option<u32>,
    needs_bpcc: bool,
    has_bpcc: bool,
    depths: Vec<u32>,
    colr: Vec<Colr>,
}

fn read_box_headers(data: &[u8], info: &mut Info, depth: usize) {
    if depth > 4 {
        return;
    }
    let mut pos = 0_usize;
    let mut count = 0_usize;
    while pos + 8 <= data.len() && count < MAX_BOXES {
        count += 1;
        let size32 = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap_or([0; 4]));
        let kind = &data[pos + 4..pos + 8];
        let (header, length) = if size32 == 1 {
            if pos + 16 > data.len() {
                break;
            }
            let size64 = u64::from_be_bytes(data[pos + 8..pos + 16].try_into().unwrap_or([0; 8]));
            let Ok(size) = usize::try_from(size64) else {
                break;
            };
            (16_usize, size)
        } else if size32 == 0 {
            (8_usize, data.len() - pos)
        } else {
            (8_usize, size32 as usize)
        };
        if length < header || pos.saturating_add(length) > data.len() {
            break;
        }
        let body = &data[pos + header..pos + length];
        match kind {
            b"jp2h" => read_box_headers(body, info, depth + 1),
            b"ihdr" if body.len() >= 11 => {
                info.channels = Some(u16::from_be_bytes([body[8], body[9]]) as u32);
                let bpc = body[10];
                if bpc == 255 {
                    info.needs_bpcc = true;
                } else {
                    info.ihdr_depth = Some(bpc as u32 + 1);
                }
            }
            b"bpcc" => {
                info.has_bpcc = true;
                info.depths = body
                    .iter()
                    .take(MAX_COMPONENTS)
                    .map(|byte| *byte as u32 + 1)
                    .collect();
            }
            b"colr" if body.len() >= 3 => {
                let enum_cs = if body[0] == 1 && body.len() >= 7 {
                    Some(u32::from_be_bytes(body[3..7].try_into().unwrap_or([0; 4])))
                } else {
                    None
                };
                info.colr.push(Colr {
                    method: body[0],
                    approx: body[2],
                    enum_cs,
                });
            }
            _ => {}
        }
        pos += length;
    }
}

fn read_codestream(data: &[u8], info: &mut Info) {
    let mut pos = 2_usize;
    while pos + 2 <= data.len() {
        if data[pos] != 0xFF {
            break;
        }
        let code = data[pos + 1];
        if matches!(code, 0x4F | 0x93 | 0xD9) {
            pos += 2;
            continue;
        }
        if pos + 4 > data.len() {
            break;
        }
        let length = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        if length < 2 || pos + 2 + length > data.len() {
            break;
        }
        if code == 0x51 {
            let body = &data[pos + 4..pos + 2 + length];
            if body.len() >= 36 {
                let count = u16::from_be_bytes([body[34], body[35]]) as usize;
                info.channels = Some(count as u32);
                let mut depths = Vec::new();
                for index in 0..count.min(MAX_COMPONENTS) {
                    let offset = 36 + index * 3;
                    if offset + 1 > body.len() {
                        break;
                    }
                    depths.push((body[offset] & 0x7F) as u32 + 1);
                }
                info.depths = depths;
            }
            break;
        }
        pos += 2 + length;
    }
}

fn parse(data: &[u8]) -> Option<Info> {
    if data.len() >= 12 && &data[4..8] == b"jP  " && data[8..12] == [0x0D, 0x0A, 0x87, 0x0A] {
        let mut info = Info::default();
        read_box_headers(data, &mut info, 0);
        return Some(info);
    }
    if data.starts_with(&[0xFF, 0x4F]) {
        let mut info = Info::default();
        read_codestream(data, &mut info);
        return Some(info);
    }
    None
}

fn check_image(data: &[u8], part: &[u8], name: &str) -> Vec<Finding> {
    let Some(info) = parse(data) else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    macro_rules! push {
        ($($arg:tt)*) => {
            findings.push(Finding {
                check: "pdfa-jpeg2000",
                clause: clause(part),
                detail: format!($($arg)*),
            })
        };
    }
    if let Some(channels) = info.channels
        && !matches!(channels, 1 | 3 | 4)
    {
        push!("JPEG2000 image `/{name}` has {channels} colour channels; PDF/A permits 1, 3 or 4");
    }
    if info.colr.len() > 1 {
        let best = info.colr.iter().filter(|colr| colr.approx == 1).count();
        if best != 1 {
            push!(
                "JPEG2000 image `/{name}` has {} colour space specifications and {best} with APPROX 1; PDF/A requires exactly one",
                info.colr.len()
            );
        }
    }
    for (index, colr) in info.colr.iter().enumerate() {
        if !matches!(colr.method, 1..=3) {
            push!(
                "JPEG2000 image `/{name}` colr box {index} has METH {:#04x}; PDF/A permits 0x01, 0x02 or 0x03",
                colr.method
            );
        }
        if colr.method == 1 && colr.enum_cs == Some(19) {
            push!(
                "JPEG2000 image `/{name}` uses enumerated colour space 19 (CIEJab), which PDF/A forbids"
            );
        }
    }
    let bad_depth = |depth: u32| !(1..=38).contains(&depth);
    if info.has_bpcc {
        if info.depths.iter().any(|depth| bad_depth(*depth)) {
            push!("JPEG2000 image `/{name}` has a colour-channel bit depth outside 1 to 38");
        }
        let first = info.depths.first().copied();
        if let Some(first) = first
            && info.depths.iter().any(|depth| *depth != first)
        {
            push!("JPEG2000 image `/{name}` has colour channels with differing bit depths");
        }
    } else {
        if info.needs_bpcc {
            push!(
                "JPEG2000 image `/{name}` ihdr marks per-component bit depths but has no bpcc box"
            );
        }
        if let Some(depth) = info.ihdr_depth
            && bad_depth(depth)
        {
            push!("JPEG2000 image `/{name}` has bit depth {depth} outside 1 to 38");
        }
        if info.depths.iter().any(|depth| bad_depth(*depth)) {
            push!("JPEG2000 image `/{name}` has a colour-channel bit depth outside 1 to 38");
        }
        let first = info.depths.first().copied();
        if let Some(first) = first
            && info.depths.iter().any(|depth| *depth != first)
        {
            push!("JPEG2000 image `/{name}` has colour channels with differing bit depths");
        }
    }
    findings
}

fn has_jpx_filter(document: &Document, dict: &Dictionary) -> bool {
    let Some(filter) = dict.get(b"Filter") else {
        return false;
    };
    let is_jpx = |name: &[u8]| name == b"JPXDecode";
    match resolve(document, filter) {
        Some(Object::Name(name)) => is_jpx(&name),
        Some(Object::Array(items)) => items.iter().any(
            |item| matches!(resolve(document, item), Some(Object::Name(name)) if is_jpx(&name)),
        ),
        _ => false,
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
            let id = match value {
                Object::Reference(id) => {
                    if !self.seen_xobjects.insert(*id) {
                        continue;
                    }
                    Some(*id)
                }
                _ => None,
            };
            let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                continue;
            };
            let subtype = stream
                .dict()
                .get(b"Subtype")
                .and_then(|value| resolve_name(self.document, value));
            match subtype.as_deref() {
                Some(b"Image") if has_jpx_filter(self.document, stream.dict()) => {
                    let bytes = match id {
                        Some(id) => self.document.image_stream_data(id).ok(),
                        None => {
                            let filter = stream.dict().get(b"Filter");
                            if matches!(resolve(self.document, filter.unwrap_or(&Object::Null)), Some(Object::Name(name)) if name == b"JPXDecode")
                            {
                                Some(stream.data().to_vec())
                            } else {
                                None
                            }
                        }
                    };
                    if let Some(bytes) = bytes {
                        let name = String::from_utf8_lossy(name);
                        self.findings.extend(check_image(&bytes, self.part, &name));
                    }
                }
                Some(b"Form") => {
                    if let Some(child) = stream
                        .dict()
                        .get(b"Resources")
                        .and_then(|value| resolve_dict(self.document, value))
                    {
                        self.resources(&child, depth + 1);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Run the JPEG2000 image clauses for PDF/A-2/3/4.
pub(crate) fn jpeg2000_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        if let Some(resources) = &page.resources {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
