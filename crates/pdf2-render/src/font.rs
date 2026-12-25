//! Fonts for text rendering: a provider trait, a built-in base-14 fallback,
//! TrueType outlines through `ttf-parser`, and CFF outlines — CID-keyed or
//! plain — by wrapping the bare CFF program in the smallest OpenType container
//! `ttf-parser` will read.
//!
//! The wrapper exists because PDF carries two shapes of CFF: `/Subtype
//! /OpenType` (already an sfnt, read directly) and `/Subtype /CIDFontType0C` or
//! `/Type1C` (a bare CFF table, which `ttf-parser` refuses: "Invalid sfnt
//! version"). Five synthesised tables — `head`, `hhea`, `maxp`, `hmtx` and the
//! program itself — are enough, and the decision, its measurements and what it
//! refuses are in `docs/adr/0003-cff-without-a-dependency.md`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use pdf2::Encoding;
use read_fonts::TableProvider;
use read_fonts::tables::cmap::{CmapSubtable, PlatformId};
use read_fonts::types::GlyphId;
use skrifa::MetadataProvider;

use crate::geom::Point;

/// Parse the first face in an sfnt or TrueType collection.
fn face(data: &[u8]) -> Option<read_fonts::FontRef<'_>> {
    read_fonts::FontRef::from_index(data, 0).ok()
}

/// Whether a cmap record is Unicode-compatible in the same cases as the old
/// backend. In particular, Windows full-repertoire maps must use format 12 or
/// 13; a Windows symbol map is not a Unicode map for simple-font lookup.
fn is_unicode_cmap(platform: PlatformId, encoding: u16, subtable: &CmapSubtable<'_>) -> bool {
    match platform {
        PlatformId::Unicode => true,
        PlatformId::Windows if encoding == 1 => true,
        PlatformId::Windows => {
            encoding == 10 && matches!(subtable, CmapSubtable::Format12(_) | CmapSubtable::Format13(_))
        }
        _ => false,
    }
}

/// Read-fonts uses a 32-bit glyph id and can return .notdef as a successful
/// mapping. PDF's simple-font path uses the old backend's 16-bit, non-zero id.
fn cmap_glyph(id: read_fonts::types::GlyphId) -> Option<u16> {
    u16::try_from(id.to_u32()).ok().filter(|id| *id != 0)
}

/// A font's parsed answers, shared by its clones.
///
/// `ttf-parser` borrows the program, so a parsed face cannot outlive the call
/// that made it — but its answers can. Two maps memoise the expensive steps:
/// character → glyph id (the `cmap` lookup) and glyph id → outline. Measured on
/// `book.pdf` at scale 0.25, where the rasteriser is not the bottleneck, this
/// halves the page: 5.4 ms → 3.9 ms.
#[derive(Debug, Default)]
pub struct Cache {
    /// Character → glyph id, `None` when the `cmap` does not cover it.
    pub(crate) cmap: BTreeMap<char, Option<u16>>,
    /// Code → glyph id through a Macintosh Roman `(1,0)` subtable, when there is one.
    pub(crate) mac: BTreeMap<u8, Option<u16>>,
    /// Glyph id → outline and advance, shared by clones: a page asks for the
    /// same letter hundreds of times and a clone per draw was most of its allocations.
    pub(crate) glyphs: BTreeMap<u32, Option<Rc<Glyph>>>,
    /// Code → outline and local bounds, paid once per code on a page of prose.
    pub(crate) codes: BTreeMap<u8, (Rc<Glyph>, [f64; 4])>,
}

/// The shared cache behind a font's clones.
pub type GlyphCache = Rc<RefCell<Cache>>;

/// One glyph's outline in em units: y grows upwards, the baseline is y = 0 and
/// one em is 1.0.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Glyph {
    /// Closed contours of the outline.
    pub contours: Vec<Vec<Point>>,
    /// Advance width in em units.
    pub advance: f64,
}

/// A resolved font ready to place glyphs.
#[derive(Debug, Clone)]
pub enum Font {
    /// The built-in fallback: a 5×7 bitmap alphabet, used when the document
    /// carries no usable font program that this renderer has a face for.
    Builtin {
        /// Code → character table.
        encoding: Encoding,
    },
    /// One of the standard-14 text faces (Helvetica, Times, Courier), drawn
    /// from a bundled metric-compatible outline program rather than the
    /// bitmap fallback. The program supplies shapes only; a document's
    /// `/Widths` still drives placement.
    Base14 {
        /// Code → character table.
        encoding: Encoding,
        /// The bundled TrueType program.
        data: &'static [u8],
        /// Parsed answers, shared by clones.
        cache: GlyphCache,
    },
    /// An embedded Type 1 program (`/FontFile`), whose glyphs are charstrings
    /// (`crate::type1`). A simple font's code reaches a glyph through its
    /// encoding's *name*, so the program is indexed by the character each name
    /// stands for.
    Type1 {
        /// Code → character table.
        encoding: Encoding,
        /// The parsed program, shared with the clones of this font.
        program: Rc<crate::type1::Program>,
        /// Character → glyph name, for the names the library can resolve.
        names: std::collections::HashMap<char, Vec<u8>>,
    },
    /// An embedded CFF program, wrapped so the outlines come out of the same
    /// code path as TrueType. CID-keyed fonts select glyphs through their
    /// charset, not by using the CID as a glyph id.
    Cff {
        /// Code → character table, for the (rare) simple CFF font.
        encoding: Encoding,
        /// The program as sfnt bytes.
        data: Vec<u8>,
        /// CID → glyph id from the CFF charset, empty when the font is not
        /// CID-keyed.
        cid_to_gid: Vec<(u16, u16)>,
        /// A **simple** (non-CID) CFF font selects its glyphs by name: the
        /// charset names each glyph, and a code reaches one through the
        /// encoding's character. A bare CFF carries no `cmap`, so this is the
        /// only route to its outlines.
        names: std::collections::HashMap<char, u16>,
        /// Parsed answers, shared by clones.
        cache: GlyphCache,
    },
    /// An embedded TrueType program.
    TrueType {
        /// Code → character table.
        encoding: Encoding,
        /// The font program, still compressed in the PDF sense is not our
        /// business: this is the decoded `/FontFile2`.
        data: Vec<u8>,
        /// Whether the program carries a `cmap` table at all: when it does not,
        /// a simple font's code is the glyph id.
        has_cmap: bool,
        /// Whether a Macintosh Roman `(1,0)` subtable is present, which is the one
        /// a writer's own codes can be looked up in when the Unicode map is absent.
        has_mac_cmap: bool,
        /// Parsed answers, shared by clones.
        cache: GlyphCache,
    },
}

/// The bundled standard-14 outlines: [Sans, Serif, Mono] ×
/// [Regular, Bold, Italic, BoldItalic]. Generated from Liberation 2.1.5 and
/// renamed "Pdf2…" under OFL-1.1; see `src/data/liberation/README.md`.
const BASE14_FACES: [[&[u8]; 4]; 3] = [
    [
        include_bytes!("data/liberation/Pdf2Sans-Regular.ttf"),
        include_bytes!("data/liberation/Pdf2Sans-Bold.ttf"),
        include_bytes!("data/liberation/Pdf2Sans-Italic.ttf"),
        include_bytes!("data/liberation/Pdf2Sans-BoldItalic.ttf"),
    ],
    [
        include_bytes!("data/liberation/Pdf2Serif-Regular.ttf"),
        include_bytes!("data/liberation/Pdf2Serif-Bold.ttf"),
        include_bytes!("data/liberation/Pdf2Serif-Italic.ttf"),
        include_bytes!("data/liberation/Pdf2Serif-BoldItalic.ttf"),
    ],
    [
        include_bytes!("data/liberation/Pdf2Mono-Regular.ttf"),
        include_bytes!("data/liberation/Pdf2Mono-Bold.ttf"),
        include_bytes!("data/liberation/Pdf2Mono-Italic.ttf"),
        include_bytes!("data/liberation/Pdf2Mono-BoldItalic.ttf"),
    ],
];

/// Strip a six-uppercase-letter subset prefix (`ABCDEF+Helvetica`).
fn standard14_name(name: &[u8]) -> &[u8] {
    if name.len() > 7 && name[6] == b'+' && name[..6].iter().all(u8::is_ascii_uppercase) {
        &name[7..]
    } else {
        name
    }
}

/// ASCII case-insensitive substring test, allocation-free for `no_std` builds.
fn contains_ascii_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.windows(needle.len()).any(|window| {
        window
            .iter()
            .zip(needle)
            .all(|(left, right)| left.eq_ignore_ascii_case(right))
    })
}

/// Regular (0), Bold (1), Italic (2), or BoldItalic (3) from name tokens.
fn alias_style(name: &[u8]) -> usize {
    let bold = contains_ascii_ignore_case(name, b"bold")
        || contains_ascii_ignore_case(name, b"black")
        || contains_ascii_ignore_case(name, b"heavy")
        || contains_ascii_ignore_case(name, b"demi");
    let italic = contains_ascii_ignore_case(name, b"italic")
        || contains_ascii_ignore_case(name, b"oblique")
        || contains_ascii_ignore_case(name, b"slanted");
    usize::from(italic) * 2 + usize::from(bold)
}

/// Whether a BaseFont is Symbol or ZapfDingbats, the two standard-14 faces
/// without a metric-compatible bundled program here.
pub fn is_standard14_symbol(name: &[u8]) -> bool {
    matches!(standard14_name(name), b"Symbol" | b"ZapfDingbats")
}

impl Font {
    /// The built-in fallback with an encoding.
    pub fn builtin(encoding: Encoding) -> Self {
        Self::Builtin { encoding }
    }

    /// A standard-14 text face by `/BaseFont` name, when it is one of the
    /// Helvetica/Times/Courier families and this build carries its outlines.
    ///
    /// Non-embedded fonts in real documents carry their platform names
    /// (`ArialMT`, `Arial-BoldMT`, `TimesNewRomanPSMT`, `CourierNewPSMT`) rather
    /// than the standard-14 aliases. They are metric-compatible with Liberation
    /// Sans/Serif/Mono, so mapping them here is the difference between readable
    /// outlined text and the 5×7 bitmap fallback (which only has upper-case
    /// letters — every lower-case word came out as capitals).
    pub fn base14(encoding: Encoding, name: &[u8]) -> Option<Self> {
        let name = standard14_name(name);
        let (family, style) = match name {
            b"Helvetica" | b"Helvetica-Roman" | b"Helvetica-Regular" => (0, 0),
            b"Helvetica-Bold" => (0, 1),
            b"Helvetica-Oblique" | b"Helvetica-Italic" => (0, 2),
            b"Helvetica-BoldOblique" | b"Helvetica-BoldItalic" => (0, 3),
            b"Times" | b"Times-Roman" | b"Times-Regular" => (1, 0),
            b"Times-Bold" => (1, 1),
            b"Times-Italic" | b"Times-Oblique" => (1, 2),
            b"Times-BoldItalic" | b"Times-BoldOblique" => (1, 3),
            b"Courier" | b"Courier-Roman" | b"Courier-Regular" => (2, 0),
            b"Courier-Bold" => (2, 1),
            b"Courier-Oblique" | b"Courier-Italic" => (2, 2),
            b"Courier-BoldOblique" | b"Courier-BoldItalic" => (2, 3),
            _ => {
                let family = if contains_ascii_ignore_case(name, b"arial")
                    || contains_ascii_ignore_case(name, b"helvetica")
                    || contains_ascii_ignore_case(name, b"tahoma")
                    || contains_ascii_ignore_case(name, b"verdana")
                    || contains_ascii_ignore_case(name, b"calibri")
                    || contains_ascii_ignore_case(name, b"segoe")
                    || contains_ascii_ignore_case(name, b"dejavusans")
                    || contains_ascii_ignore_case(name, b"freesans")
                {
                    0
                } else if contains_ascii_ignore_case(name, b"times")
                    || contains_ascii_ignore_case(name, b"georgia")
                    || contains_ascii_ignore_case(name, b"garamond")
                    || contains_ascii_ignore_case(name, b"dejavuserif")
                {
                    1
                } else if contains_ascii_ignore_case(name, b"courier")
                    || contains_ascii_ignore_case(name, b"consolas")
                    || contains_ascii_ignore_case(name, b"dejavusansmono")
                {
                    2
                } else {
                    return None;
                };
                (family, alias_style(name))
            }
        };
        Some(Self::Base14 {
            cache: crate::font_hot::base14_cache(family * 4 + style, &encoding),
            encoding,
            data: BASE14_FACES[family][style],
        })
    }

    /// An embedded CFF program, bare or already wrapped in OpenType.
    ///
    /// `/CIDFontType0C` and `/Type1C` programs are a CFF table with no container;
    /// they are wrapped here so the same outline code reads them.
    pub fn cff(encoding: Encoding, data: Vec<u8>) -> Option<Self> {
        let wrapped = data.starts_with(b"OTTO");
        let table: Vec<u8> = if wrapped {
            cff_table_of_sfnt(&data)?.to_vec()
        } else {
            data.clone()
        };
        let (charset_at, glyphs) = cff_layout(&table)?;
        // A CID-keyed font's Top DICT declares an ROS; without one the charset
        // holds *names* (SIDs), which is what a simple font selects by.
        let cid_to_gid = if top_dict_declares_ros(&table) {
            cff_charset(&table, charset_at, glyphs)
        } else {
            Vec::new()
        };
        let program = if wrapped {
            data
        } else {
            wrap_cff(&table, glyphs)?
        };
        // Parse once here so a program that cannot be read is rejected at load,
        // not at the first glyph.
        let face = face(&program)?;
        let names = if cid_to_gid.is_empty() {
            glyph_names(&face)
        } else {
            std::collections::HashMap::new()
        };
        Some(Self::Cff {
            encoding,
            data: program,
            cid_to_gid,
            names,
            cache: GlyphCache::default(),
        })
    }

    /// A Type 1 program, indexed by the character each glyph name stands for.
    ///
    /// `None` when the program has no usable glyphs, which is what makes the
    /// caller fall back rather than draw nothing.
    pub fn type1(encoding: Encoding, program: crate::type1::Program) -> Option<Self> {
        if !program.is_usable() {
            return None;
        }
        let mut names = std::collections::HashMap::new();
        for name in program.names() {
            if let Some(character) = pdf2::encoding::glyph_name_character(name) {
                names.entry(character).or_insert_with(|| name.to_vec());
            }
        }
        Some(Self::Type1 {
            encoding,
            program: Rc::new(program),
            names,
        })
    }

    /// An embedded TrueType program, rejected when it cannot be parsed.
    pub fn true_type(encoding: Encoding, data: Vec<u8>) -> Option<Self> {
        let face = face(&data)?;
        if face.head().ok()?.units_per_em() == 0 {
            return None;
        }
        // A `cmap` *table* is not the same as a `cmap` we can consult: the CV this
        // renderer was chasing carries one with a single **Mac Roman** (1,0)
        // subtable, and a Unicode-only lookup found nothing in it — every glyph
        // resolved to `None`, the page drew air, and no report fired because the
        // table existed. Both flavours count as usable now; neither, and the font
        // is reported (`font:TrueType-without-cmap`) rather than looking blank.
        let mut has_cmap = false;
        let mut has_mac_cmap = false;
        if let Ok(cmap) = face.cmap() {
            for record in cmap.encoding_records() {
                let Ok(subtable) = record.subtable(cmap.offset_data()) else {
                    continue;
                };
                if is_unicode_cmap(record.platform_id(), record.encoding_id(), &subtable) {
                    has_cmap = true;
                }
                if record.is_mac_roman() {
                    has_cmap = true;
                    has_mac_cmap = true;
                }
            }
        }
        Some(Self::TrueType {
            encoding,
            data,
            has_cmap,
            has_mac_cmap,
            cache: GlyphCache::default(),
        })
    }

    /// The outline and advance for a byte code, or `None` when there is no
    /// glyph for it.
    ///
    /// A simple font's code goes through its encoding to a character, and the
    /// character through the program's `cmap` to a glyph id. A program with **no
    /// `cmap` table at all** cannot be consulted that way, and the files that
    /// lack one mean the code *is* the glyph id — pdf.js's
    /// `TrueType_without_cmap.pdf` is the case, and refusing to guess drew a
    /// blank page while reporting nothing at all.
    /// The character a code stands for, in this font's encoding.
    ///
    /// What a text layer needs: a code with no character is a glyph the page
    /// shows but no reader can quote, and it stays a box with no text.
    pub fn character(&self, code: u8) -> Option<char> {
        let encoding = match self {
            Self::Builtin { encoding }
            | Self::Base14 { encoding, .. }
            | Self::Type1 { encoding, .. }
            | Self::Cff { encoding, .. }
            | Self::TrueType { encoding, .. } => encoding,
        };
        encoding.character(code)
    }

    pub fn glyph(&self, code: u8) -> Option<Glyph> {
        self.glyph_shared(code).map(|glyph| (*glyph).clone())
    }

    /// [`Font::glyph`] sharing the outline instead of copying it: the walker
    /// only reads the contours, and a memoised glyph is one [`Rc`] clone.
    pub(crate) fn glyph_shared(&self, code: u8) -> Option<Rc<Glyph>> {
        match self {
            Self::Builtin { encoding } => builtin_glyph(encoding.character(code)?).map(Rc::new),
            Self::Base14 {
                encoding,
                data,
                cache,
            } => {
                let character = encoding.character(code)?;
                let id = glyph_id(data, cache, character)?;
                cached_glyph(data, cache, id)
            }
            Self::Type1 {
                encoding,
                program,
                names,
            } => {
                let character = encoding.character(code)?;
                program.glyph(names.get(&character)?).map(Rc::new)
            }
            Self::TrueType {
                encoding,
                data,
                cache,
                has_mac_cmap,
                ..
            } => {
                // The encoding gives a character, and the character the `cmap`
                // a glyph. But a subset writer may put a glyph at a code the
                // PDF encoding does not name — an undefined Mac Roman code,
                // say — while the font's own Mac Roman `cmap` still maps that
                // code to a glyph. So the encoding's character is a preference,
                // not a gate: when it names nothing, a Mac Roman `cmap` is
                // still consulted by code.
                let id = encoding
                    .character(code)
                    .and_then(|character| glyph_id(data, cache, character))
                    .or_else(|| {
                        has_mac_cmap
                            .then(|| mac_glyph_id(data, cache, code))
                            .flatten()
                    })?;
                cached_glyph(data, cache, id)
            }
            Self::Cff {
                encoding,
                data,
                names,
                cache,
                ..
            } => {
                let character = encoding.character(code)?;
                // A simple (non-CID) CFF font reaches its glyphs through the
                // charset's names; a CID-keyed one through the CID it is asked
                // for, which is the composite path.
                let id = if names.is_empty() {
                    glyph_id(data, cache, character)?
                } else {
                    GlyphId::from(*names.get(&character)?)
                };
                cached_glyph(data, cache, id)
            }
        }
    }

    /// Whether glyphs are selectable at all — the name map of a simple CFF, a
    /// `cmap` of a TrueType program.
    pub fn has_glyph_names(&self) -> bool {
        match self {
            Self::Type1 { names, .. } => !names.is_empty(),
            Self::Cff { names, .. } => !names.is_empty(),
            Self::TrueType { has_cmap, .. } => *has_cmap,
            Self::Builtin { .. } => false,
            Self::Base14 { .. } => true,
        }
    }

    /// Whether this font has a character map at all.
    ///
    /// A simple TrueType program with none cannot be decoded from its codes, so
    /// the caller reports the page instead of drawing an empty one.
    pub fn has_character_map(&self) -> bool {
        match self {
            Self::Builtin { .. } | Self::Base14 { .. } | Self::Cff { .. } | Self::Type1 { .. } => {
                true
            }
            Self::TrueType { has_cmap, .. } => *has_cmap,
        }
    }

    /// The advance of a code in em units, falling back to the built-in metric.
    pub fn advance(&self, code: u8) -> f64 {
        self.glyph_shared(code)
            .map_or(BUILTIN_ADVANCE, |glyph| glyph.advance)
    }

    /// The outline for a glyph id, which is how composite (Type 0) fonts select
    /// glyphs: a CID maps to an id through `/CIDToGIDMap`, not through a cmap.
    ///
    /// The built-in bitmap alphabet has no glyph ids, so it has no answer here.
    pub fn glyph_by_id(&self, id: u16) -> Option<Glyph> {
        self.glyph_by_id_shared(id).map(|glyph| (*glyph).clone())
    }

    /// [`Font::glyph_by_id`] sharing the outline instead of copying it.
    pub(crate) fn glyph_by_id_shared(&self, id: u16) -> Option<Rc<Glyph>> {
        match self {
            Self::Builtin { .. } => None,
            Self::Base14 { data, cache, .. } => {
                cached_glyph(data, cache, GlyphId::from(id))
            }
            Self::TrueType { data, cache, .. } => {
                cached_glyph(data, cache, GlyphId::from(id))
            }
            Self::Type1 { .. } => None,
            Self::Cff {
                data,
                cid_to_gid,
                cache,
                ..
            } => {
                // In a CID-keyed CFF the charset maps glyph ids to CIDs, so a
                // CID has to be looked up rather than used as the glyph id.
                let glyph = cid_to_gid
                    .iter()
                    .find(|(cid, _)| *cid == id)
                    .map_or(id, |(_, gid)| *gid);
                cached_glyph(data, cache, GlyphId::from(glyph))
            }
        }
    }
}

/// The character each glyph of a simple CFF font is named for.
///
/// A name that is not a character name (`/uni20AC` style is handled by the
/// library's table) simply does not appear, and the code that would have
/// selected it draws nothing rather than a wrong glyph.
fn glyph_names(face: &read_fonts::FontRef<'_>) -> std::collections::HashMap<char, u16> {
    let mut map = std::collections::HashMap::new();
    let glyph_count = face
        .selected_maxp()
        .map(|maxp| maxp.num_glyphs())
        .unwrap_or_default();
    let names = face.glyph_names();
    for id in 0..glyph_count {
        let glyph_id = GlyphId::from(id);
        let Some(name) = names.get(glyph_id) else {
            continue;
        };
        if name.is_synthesized() {
            continue;
        }
        if let Some(character) = pdf2::encoding::glyph_name_character(name.as_str().as_bytes())
            && let Ok(id) = u16::try_from(id)
        {
            map.entry(character).or_insert(id);
        }
    }
    map
}

/// A character's glyph id, memoised: the `cmap` lookup needs a parsed face.
fn glyph_id(data: &[u8], cache: &GlyphCache, character: char) -> Option<GlyphId> {
    if let Some(cached) = cache.borrow().cmap.get(&character) {
        return cached.map(GlyphId::from);
    }
    let face = face(data)?;
    let found = face.cmap().ok().and_then(|cmap| {
        for record in cmap.encoding_records() {
            let Ok(subtable) = record.subtable(cmap.offset_data()) else {
                continue;
            };
            if !is_unicode_cmap(record.platform_id(), record.encoding_id(), &subtable) {
                continue;
            }
            if let Some(id) = subtable
                .map_codepoint(u32::from(character))
                .and_then(cmap_glyph)
            {
                return Some(id);
            }
        }
        None
    });
    cache.borrow_mut().cmap.insert(character, found);
    found.map(GlyphId::from)
}

/// A glyph through the font's Macintosh Roman `(1,0)` subtable, by the code.
///
/// A PDF code for a simple font *is* a byte of the font's encoding, and when the
/// program's own `cmap` is Mac Roman that byte is the subtable's code — no Unicode
/// step, which is exactly the step that was failing.
fn mac_glyph_id(data: &[u8], cache: &GlyphCache, code: u8) -> Option<GlyphId> {
    if let Some(cached) = cache.borrow().mac.get(&code) {
        return cached.map(GlyphId::from);
    }
    let face = face(data)?;
    let found = face.cmap().ok().and_then(|cmap| {
        for record in cmap.encoding_records() {
            if !record.is_mac_roman() {
                continue;
            }
            let Ok(subtable) = record.subtable(cmap.offset_data()) else {
                continue;
            };
            if let Some(id) = subtable
                .map_codepoint(u32::from(code))
                .and_then(cmap_glyph)
            {
                return Some(id);
            }
        }
        None
    });
    cache.borrow_mut().mac.insert(code, found);
    found.map(GlyphId::from)
}

/// An outline and advance, memoised: the parse is the expensive part.
fn cached_glyph(data: &[u8], cache: &GlyphCache, id: GlyphId) -> Option<Rc<Glyph>> {
    if let Some(cached) = cache.borrow().glyphs.get(&id.to_u32()) {
        return cached.clone();
    }
    let glyph = glyph_from_face(data, id).map(Rc::new);
    cache.borrow_mut().glyphs.insert(id.to_u32(), glyph.clone());
    glyph
}

/// Wrap a bare CFF table in the smallest OpenType container `ttf-parser` reads.
///
/// The synthesised tables say only what outlines need: 1000 units per em (CFF's
/// default `/FontMatrix` is 0.001), the glyph count from the CFF `CharStrings`
/// INDEX, and zero advances, because a CID font's advances come from `/W` in the
/// PDF. Checksums are left zero: `ttf-parser` does not read them, and inventing
/// them would be a claim nobody checks.
fn wrap_cff(cff: &[u8], glyphs: u16) -> Option<Vec<u8>> {
    let mut head = [0_u8; 54];
    head[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
    head[4..8].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
    head[12..16].copy_from_slice(&0x5F0F_3CF5_u32.to_be_bytes());
    head[18..20].copy_from_slice(&1000_u16.to_be_bytes());
    let mut hhea = [0_u8; 36];
    hhea[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
    hhea[34..36].copy_from_slice(&glyphs.to_be_bytes());
    let mut maxp = [0_u8; 6];
    maxp[0..4].copy_from_slice(&0x0000_5000_u32.to_be_bytes());
    maxp[4..6].copy_from_slice(&glyphs.to_be_bytes());
    let hmtx = vec![0_u8; usize::from(glyphs) * 4];

    let tables: [(&[u8; 4], &[u8]); 5] = [
        (b"CFF ", cff),
        (b"head", &head),
        (b"hhea", &hhea),
        (b"hmtx", &hmtx),
        (b"maxp", &maxp),
    ];
    let count = u16::try_from(tables.len()).ok()?;
    let mut out = Vec::with_capacity(cff.len() + 256);
    out.extend_from_slice(&0x4F54_544F_u32.to_be_bytes());
    out.extend_from_slice(&count.to_be_bytes());
    let pow2 = 1_u32 << u32::from(count).ilog2();
    #[allow(clippy::cast_possible_truncation)]
    let search_range = pow2 * 16;
    out.extend_from_slice(&u16::try_from(search_range).ok()?.to_be_bytes());
    #[allow(clippy::cast_possible_truncation)]
    let entry_selector = count.trailing_zeros() as u16;
    out.extend_from_slice(&entry_selector.to_be_bytes());
    #[allow(clippy::cast_possible_truncation)]
    let range_shift = (u32::from(count) * 16).saturating_sub(search_range) as u16;
    out.extend_from_slice(&range_shift.to_be_bytes());

    let mut offset = 12 + usize::from(count) * 16;
    let mut body: Vec<u8> = Vec::with_capacity(cff.len() + 128);
    for (tag, data) in &tables {
        let mut table = data.to_vec();
        while !table.len().is_multiple_of(4) {
            table.push(0);
        }
        out.extend_from_slice(*tag);
        out.extend_from_slice(&0_u32.to_be_bytes());
        out.extend_from_slice(&u32::try_from(offset).ok()?.to_be_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).ok()?.to_be_bytes());
        offset += table.len();
        body.extend_from_slice(&table);
    }
    out.extend_from_slice(&body);
    Some(out)
}

/// The `CFF ` table inside an OpenType file.
fn cff_table_of_sfnt(data: &[u8]) -> Option<&[u8]> {
    let count = usize::from(u16::from_be_bytes([*data.get(4)?, *data.get(5)?]));
    for index in 0..count {
        let at = 12 + index * 16;
        if data.get(at..at + 4)? == b"CFF " {
            let offset = u32::from_be_bytes([
                *data.get(at + 8)?,
                *data.get(at + 9)?,
                *data.get(at + 10)?,
                *data.get(at + 11)?,
            ]);
            let length = u32::from_be_bytes([
                *data.get(at + 12)?,
                *data.get(at + 13)?,
                *data.get(at + 14)?,
                *data.get(at + 15)?,
            ]);
            let start = usize::try_from(offset).ok()?;
            let end = start.checked_add(usize::try_from(length).ok()?)?;
            return data.get(start..end);
        }
    }
    None
}

/// The Top DICT of the first font in a CFF table.
fn cff_top_dict(cff: &[u8]) -> Option<&[u8]> {
    let header_size = usize::from(*cff.get(2)?);
    let (_, after_name) = cff_index(cff, header_size)?;
    let (top_count, _) = cff_index(cff, after_name)?;
    if top_count == 0 {
        return None;
    }
    cff_index_item(cff, after_name, 0)
}

/// Decode one CFF DICT number at `index`.
fn cff_dict_real(dict: &[u8], mut index: usize) -> Option<(f64, usize)> {
    let mut text = String::new();
    'outer: loop {
        let byte = *dict.get(index)?;
        index += 1;
        for nibble in [byte >> 4, byte & 0x0f] {
            match nibble {
                0..=9 => text.push(char::from(b'0' + nibble)),
                0x0a => text.push('.'),
                0x0b => text.push('e'),
                0x0c => text.push_str("e-"),
                0x0e => text.push('-'),
                0x0f => break 'outer,
                _ => {}
            }
        }
    }
    text.parse::<f64>().ok().map(|value| (value, index))
}

/// Read a CFF Top DICT `/FontMatrix` (12 7), defaulting to 0.001 scale.
fn top_dict_font_matrix(dict: &[u8]) -> Option<[f64; 6]> {
    let default = [0.001, 0.0, 0.0, 0.001, 0.0, 0.0];
    let mut operands: Vec<f64> = Vec::new();
    let mut index = 0;
    while index < dict.len() {
        let byte = *dict.get(index)?;
        index += 1;
        let value = match byte {
            28 => {
                let value = i16::from_be_bytes([*dict.get(index)?, *dict.get(index + 1)?]);
                index += 2;
                f64::from(value)
            }
            29 => {
                let mut bytes = [0_u8; 4];
                for (offset, slot) in bytes.iter_mut().enumerate() {
                    *slot = *dict.get(index + offset)?;
                }
                index += 4;
                f64::from(i32::from_be_bytes(bytes))
            }
            30 => {
                let (value, next) = cff_dict_real(dict, index)?;
                index = next;
                value
            }
            32..=246 => f64::from(byte) - 139.0,
            247..=250 => {
                let next = f64::from(*dict.get(index)?);
                index += 1;
                (f64::from(byte) - 247.0) * 256.0 + next + 108.0
            }
            251..=254 => {
                let next = f64::from(*dict.get(index)?);
                index += 1;
                -(f64::from(byte) - 251.0) * 256.0 - next - 108.0
            }
            0..=21 => {
                if byte == 12 {
                    let second = *dict.get(index)?;
                    index += 1;
                    if second == 7 && operands.len() >= 6 {
                        let mut matrix = [0.0; 6];
                        matrix.copy_from_slice(&operands[operands.len() - 6..]);
                        return Some(matrix);
                    }
                }
                operands.clear();
                continue;
            }
            _ => {
                operands.clear();
                continue;
            }
        };
        operands.push(value);
    }
    Some(default)
}

/// The `/FontMatrix` of a CFF table, defaulting to the CFF 0.001 matrix.
fn cff_font_matrix(cff: &[u8]) -> [f64; 6] {
    cff_top_dict(cff)
        .and_then(top_dict_font_matrix)
        .unwrap_or([0.001, 0.0, 0.0, 0.001, 0.0, 0.0])
}

/// A CFF table's charset offset and glyph count.
fn cff_layout(cff: &[u8]) -> Option<(usize, u16)> {
    let header_size = usize::from(*cff.get(2)?);
    let (_, after_name) = cff_index(cff, header_size)?;
    let (top_count, after_top) = cff_index(cff, after_name)?;
    if top_count == 0 {
        return None;
    }
    let (_, after_strings) = cff_index(cff, after_top)?;
    let (_, after_global_subrs) = cff_index(cff, after_strings)?;
    let _ = after_global_subrs;
    let top_dict = cff_index_item(cff, after_name, 0)?;
    let charstrings_at = top_dict_operator(top_dict, 17)?;
    let (glyphs, _) = cff_index(cff, charstrings_at)?;
    let charset_at = top_dict_operator(top_dict, 15).unwrap_or(0);
    Some((charset_at, u16::try_from(glyphs).ok()?))
}

/// Whether the Top DICT declares an ROS (registry, ordering, supplement), which
/// is what makes a CFF font CID-keyed (`9.7.4` of the CFF spec).
fn top_dict_declares_ros(cff: &[u8]) -> bool {
    let Some(header_size) = cff.get(2).map(|size| usize::from(*size)) else {
        return false;
    };
    let Some((_, after_name)) = cff_index(cff, header_size) else {
        return false;
    };
    let Some(dict) = cff_index_item(cff, after_name, 0) else {
        return false;
    };
    // Operator 12 30 (ROS): operands, then the two bytes, in that order.
    dict.array_windows::<2>().any(|window| window == &[12, 30])
}

/// The CID → glyph id pairs a CID-keyed CFF charset declares.
///
/// Formats 0, 1 and 2 are read; the three predefined charsets (offsets 0, 1 and
/// 2) are the standard Latin character sets, which are not CID-keyed, so they
/// yield no pairs and the CID is used as the glyph id.
fn cff_charset(cff: &[u8], at: usize, glyphs: u16) -> Vec<(u16, u16)> {
    let mut pairs = Vec::new();
    if at < 3 {
        return pairs;
    }
    let Some(&format) = cff.get(at) else {
        return pairs;
    };
    let mut index = at + 1;
    let mut gid = 1u16;
    match format {
        0 => {
            while gid < glyphs {
                let cid = cff
                    .get(index..index + 2)
                    .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]));
                let Some(cid) = cid else { break };
                pairs.push((cid, gid));
                gid += 1;
                index += 2;
            }
        }
        1 | 2 => {
            while gid < glyphs {
                let width = if format == 1 { 1 } else { 2 };
                let first = cff
                    .get(index..index + 2)
                    .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]));
                let left = cff.get(index + 2..index + 2 + width).map(|bytes| {
                    if width == 1 {
                        u16::from(bytes[0])
                    } else {
                        u16::from_be_bytes([bytes[0], bytes[1]])
                    }
                });
                let (Some(first), Some(left)) = (first, left) else {
                    break;
                };
                for offset in 0..=left {
                    if gid >= glyphs {
                        break;
                    }
                    pairs.push((first.wrapping_add(offset), gid));
                    gid += 1;
                }
                index += 2 + width;
            }
        }
        _ => {}
    }
    pairs
}

/// A CFF INDEX: its entry count and the offset just past it.
fn cff_index(data: &[u8], at: usize) -> Option<(usize, usize)> {
    let count = usize::from(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]));
    if count == 0 {
        return Some((0, at + 2));
    }
    let off_size = usize::from(*data.get(at + 2)?);
    if !(1..=4).contains(&off_size) {
        return None;
    }
    let offsets_at = at + 3;
    let data_at = offsets_at + (count + 1) * off_size;
    let mut last = 0;
    for index in 0..off_size {
        last = (last << 8) | usize::from(*data.get(offsets_at + count * off_size + index)?);
    }
    Some((count, data_at + last.saturating_sub(1)))
}

/// One entry of a CFF INDEX, by position.
fn cff_index_item(data: &[u8], at: usize, item: usize) -> Option<&[u8]> {
    let count = usize::from(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]));
    if item >= count {
        return None;
    }
    let off_size = usize::from(*data.get(at + 2)?);
    let offsets_at = at + 3;
    let data_at = offsets_at + (count + 1) * off_size;
    let read = |position: usize| -> Option<usize> {
        let base = offsets_at + position * off_size;
        let mut value = 0;
        for index in 0..off_size {
            value = (value << 8) | usize::from(*data.get(base + index)?);
        }
        Some(value)
    };
    let start = read(item)?;
    let end = read(item + 1)?;
    data.get(data_at + start - 1..data_at + end - 1)
}

/// The last operand of `operator` inside a CFF Top DICT.
fn top_dict_operator(dict: &[u8], operator: u8) -> Option<usize> {
    let mut operands: Vec<f64> = Vec::new();
    let mut index = 0;
    while index < dict.len() {
        let byte = *dict.get(index)?;
        index += 1;
        match byte {
            28 => {
                let value = i16::from_be_bytes([*dict.get(index)?, *dict.get(index + 1)?]);
                operands.push(f64::from(value));
                index += 2;
            }
            29 => {
                let mut bytes = [0_u8; 4];
                for (offset, slot) in bytes.iter_mut().enumerate() {
                    *slot = *dict.get(index + offset)?;
                }
                operands.push(f64::from(i32::from_be_bytes(bytes)));
                index += 4;
            }
            32..=246 => operands.push(f64::from(byte) - 139.0),
            247..=250 => {
                let next = f64::from(*dict.get(index)?);
                operands.push((f64::from(byte) - 247.0) * 256.0 + next + 108.0);
                index += 1;
            }
            251..=254 => {
                let next = f64::from(*dict.get(index)?);
                operands.push(-(f64::from(byte) - 251.0) * 256.0 - next - 108.0);
                index += 1;
            }
            30 => {
                // A real number; no Top DICT operand this module reads needs
                // one, so it is consumed and ignored.
                while index < dict.len() {
                    let nibble = dict[index];
                    index += 1;
                    if nibble & 0x0F == 0x0F || nibble >> 4 == 0x0F {
                        break;
                    }
                }
                operands.push(f64::NAN);
            }
            0..=21 => {
                if byte == 12 {
                    index += 1;
                }
                if byte == operator {
                    if let Some(value) = operands.last()
                        && value.is_finite()
                        && *value >= 0.0
                    {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        return Some(*value as usize);
                    }
                    return None;
                }
                operands.clear();
            }
            _ => operands.clear(),
        }
    }
    None
}

/// An outline for a glyph id, from a parsed TrueType program.
fn glyph_from_face(data: &[u8], glyph_id: GlyphId) -> Option<Glyph> {
    let face = ttf_parser::Face::parse(data, 0).ok()?;
    let legacy_id = ttf_parser::GlyphId(u16::try_from(glyph_id.to_u32()).ok()?);
    let units = f64::from(face.units_per_em());
    let mut builder = match cff_table_of_sfnt(data) {
        Some(cff) => OutlineBuilder::with_matrix(cff_font_matrix(cff)),
        None => OutlineBuilder::new(units),
    };
    face.outline_glyph(legacy_id, &mut builder)?;
    let advance = f64::from(face.glyph_hor_advance(legacy_id).unwrap_or(0)) / units;
    Some(Glyph {
        contours: builder.contours,
        advance,
    })
}

pub(crate) const BUILTIN_ADVANCE: f64 = 6.0 / 9.0;
const BUILTIN_CELL: f64 = 1.0 / 9.0;
const BUILTIN_WIDTH: u8 = 5;
const BUILTIN_HEIGHT: u8 = 7;

/// A 5×7 bitmap alphabet. Lowercase letters use the uppercase shapes; anything
/// without a pattern is drawn as a notdef box.
fn builtin_glyph(character: char) -> Option<Glyph> {
    let code = u8::try_from(u32::from(character)).ok()?;
    if character == ' ' {
        return Some(Glyph {
            contours: Vec::new(),
            advance: BUILTIN_ADVANCE,
        });
    }
    if let Some(rows) = glyph_rows(code) {
        return Some(Glyph {
            contours: rows_to_contours(&rows),
            advance: BUILTIN_ADVANCE,
        });
    }
    if character == '\u{2022}' {
        return Some(Glyph {
            contours: rows_to_contours(&[0, 0, 0b00100, 0b01110, 0b00100, 0, 0]),
            advance: BUILTIN_ADVANCE,
        });
    }
    // Latin-1 text is the common case for base-14 fonts, so an accented letter
    // is drawn as its unaccented base plus the mark rather than as .notdef.
    if let Some((base, accent)) = decompose(character) {
        let rows = glyph_rows(u8::try_from(u32::from(base)).unwrap_or(b'?'))
            .or_else(|| upper(base).and_then(|upper| glyph_rows(upper as u8)))
            .unwrap_or_else(notdef_rows);
        let mut contours = rows_to_contours(&rows);
        contours.extend(
            accent
                .cells()
                .iter()
                .map(|&(column, layer)| mark_cell(column, layer)),
        );
        return Some(Glyph {
            contours,
            advance: BUILTIN_ADVANCE,
        });
    }
    if character == '\u{00F8}' || character == '\u{00D8}' {
        // `ø` is `o` with a slash through it, which no mark above the box can
        // show, so the slash goes across the glyph body instead.
        let mut contours = rows_to_contours(&glyph_rows(b'O').unwrap_or_else(notdef_rows));
        contours.extend(
            [(0, 5), (1, 4), (2, 3), (3, 2), (4, 1)]
                .iter()
                .map(|&(column, layer)| mark_cell(column, layer)),
        );
        return Some(Glyph {
            contours,
            advance: BUILTIN_ADVANCE,
        });
    }
    let rows = upper(character)
        .and_then(|upper| glyph_rows(upper as u8))
        .unwrap_or_else(notdef_rows);
    Some(Glyph {
        contours: rows_to_contours(&rows),
        advance: BUILTIN_ADVANCE,
    })
}

/// A mark that can sit on a 5×7 base letter: above the glyph box (layers 0 and
/// up) or below the baseline (negative layers, used by the cedilla).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Accent {
    Acute,
    Grave,
    Circumflex,
    Diaeresis,
    Tilde,
    Ring,
    Cedilla,
}

impl Accent {
    /// Cell coordinates: `column` across the five-column box, `layer` up from
    /// the top of the glyph (layer 0 starts at 7/9 em) or, when negative, down
    /// from the baseline.
    fn cells(self) -> &'static [(u8, i8)] {
        match self {
            Self::Acute => &[(2, 0), (3, 0), (3, 1)],
            Self::Grave => &[(2, 1), (3, 1), (3, 0)],
            Self::Circumflex => &[(1, 0), (2, 1), (3, 0)],
            Self::Diaeresis => &[(1, 1), (3, 1)],
            Self::Tilde => &[(1, 1), (2, 0), (3, 1)],
            Self::Ring => &[(1, 0), (2, 1), (3, 0), (2, 0)],
            Self::Cedilla => &[(2, -1), (3, -1), (3, -2)],
        }
    }
}

/// One cell of a mark, as a rectangle in em units.
fn mark_cell(column: u8, layer: i8) -> Vec<Point> {
    let x0 = f64::from(column) * BUILTIN_CELL;
    let x1 = x0 + BUILTIN_CELL;
    let (bottom, top) = if layer < 0 {
        (
            f64::from(layer) * BUILTIN_CELL,
            f64::from(layer + 1) * BUILTIN_CELL,
        )
    } else {
        (
            f64::from(BUILTIN_HEIGHT + layer as u8) * BUILTIN_CELL,
            f64::from(BUILTIN_HEIGHT + layer as u8 + 1) * BUILTIN_CELL,
        )
    };
    vec![
        Point::new(x0, bottom),
        Point::new(x1, bottom),
        Point::new(x1, top),
        Point::new(x0, top),
    ]
}

/// The base letter and mark for a precomposed Latin-1 / Latin Extended-A
/// character the 5×7 alphabet does not carry itself.
fn decompose(character: char) -> Option<(char, Accent)> {
    let (base, accent) = match character {
        'á' | 'Á' => ('a', Accent::Acute),
        'é' | 'É' => ('e', Accent::Acute),
        'í' | 'Í' => ('i', Accent::Acute),
        'ó' | 'Ó' => ('o', Accent::Acute),
        'ú' | 'Ú' => ('u', Accent::Acute),
        'ý' | 'Ý' => ('y', Accent::Acute),
        'à' | 'À' => ('a', Accent::Grave),
        'è' | 'È' => ('e', Accent::Grave),
        'ì' | 'Ì' => ('i', Accent::Grave),
        'ò' | 'Ò' => ('o', Accent::Grave),
        'ù' | 'Ù' => ('u', Accent::Grave),
        'â' | 'Â' => ('a', Accent::Circumflex),
        'ê' | 'Ê' => ('e', Accent::Circumflex),
        'î' | 'Î' => ('i', Accent::Circumflex),
        'ô' | 'Ô' => ('o', Accent::Circumflex),
        'û' | 'Û' => ('u', Accent::Circumflex),
        'ä' | 'Ä' => ('a', Accent::Diaeresis),
        'ë' | 'Ë' => ('e', Accent::Diaeresis),
        'ï' | 'Ï' => ('i', Accent::Diaeresis),
        'ö' | 'Ö' => ('o', Accent::Diaeresis),
        'ü' | 'Ü' => ('u', Accent::Diaeresis),
        'ÿ' | 'Ÿ' => ('y', Accent::Diaeresis),
        'ã' | 'Ã' => ('a', Accent::Tilde),
        'õ' | 'Õ' => ('o', Accent::Tilde),
        'ñ' | 'Ñ' => ('n', Accent::Tilde),
        'å' | 'Å' => ('a', Accent::Ring),
        'ç' | 'Ç' => ('c', Accent::Cedilla),
        _ => return None,
    };
    Some((base, accent))
}

fn upper(character: char) -> Option<char> {
    character
        .to_uppercase()
        .next()
        .filter(|upper| *upper != character)
}

fn notdef_rows() -> [u8; BUILTIN_HEIGHT as usize] {
    [
        0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111,
    ]
}

fn rows_to_contours(rows: &[u8; BUILTIN_HEIGHT as usize]) -> Vec<Vec<Point>> {
    let mut contours = Vec::new();
    for (row, bits) in rows.iter().enumerate() {
        for column in 0..BUILTIN_WIDTH {
            let mask = 1_u8 << (BUILTIN_WIDTH - 1 - column);
            if bits & mask == 0 {
                continue;
            }
            let x0 = f64::from(column) * BUILTIN_CELL;
            let x1 = x0 + BUILTIN_CELL;
            let top = f64::from(BUILTIN_HEIGHT - 1 - row as u8) * BUILTIN_CELL;
            let bottom = top + BUILTIN_CELL;
            contours.push(vec![
                Point::new(x0, bottom),
                Point::new(x1, bottom),
                Point::new(x1, top),
                Point::new(x0, top),
            ]);
        }
    }
    contours
}

fn glyph_rows(code: u8) -> Option<[u8; 7]> {
    let rows = match code {
        b'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        b'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        b'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        b'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        b'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        b'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        b'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        b'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        b'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
        b'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        b'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        b'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        b'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        b'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        b'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        b'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        b'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        b'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        b'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        b'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        b'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        b'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        b'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        b'0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        b'1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        b'3' => [
            0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
        ],
        b'4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        b'5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        b'6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        b'7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        b'8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        b'9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        b'.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        b',' => [0, 0, 0, 0, 0b01100, 0b01100, 0b01000],
        b'!' => [
            0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100,
        ],
        b'?' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100,
        ],
        b'-' => [0, 0, 0, 0b11111, 0, 0, 0],
        b':' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
        b';' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0b01000],
        b'\'' => [0b00100, 0b00100, 0b01000, 0, 0, 0, 0],
        b'"' => [0b01010, 0b01010, 0, 0, 0, 0, 0],
        b'(' => [
            0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010,
        ],
        b')' => [
            0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000,
        ],
        b'/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        b'+' => [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
        b'=' => [0, 0, 0b11111, 0, 0b11111, 0, 0],
        b'*' => [0, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0],
        b'#' => [
            0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010,
        ],
        b'%' => [
            0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011,
        ],
        b'&' => [
            0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101,
        ],
        _ => return None,
    };
    Some(rows)
}

/// Collects `ttf-parser` outlines into em-space contours.
struct OutlineBuilder {
    units: f64,
    matrix: Option<[f64; 6]>,
    contours: Vec<Vec<Point>>,
    current: Vec<Point>,
}

impl OutlineBuilder {
    fn new(units: f64) -> Self {
        Self {
            units,
            matrix: None,
            contours: Vec::new(),
            current: Vec::new(),
        }
    }

    fn with_matrix(matrix: [f64; 6]) -> Self {
        Self {
            units: 1.0,
            matrix: Some(matrix),
            contours: Vec::new(),
            current: Vec::new(),
        }
    }

    fn point(&self, x: f32, y: f32) -> Point {
        let x = f64::from(x);
        let y = f64::from(y);
        match self.matrix {
            Some(m) => Point::new(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]),
            None => Point::new(x / self.units, y / self.units),
        }
    }

    fn finish_contour(&mut self) {
        // A contour with fewer than two points encloses no area and draws
        // nothing, but it must still be dropped: leaving its points in
        // `current` would splice them onto the front of the next contour, and
        // the edge from the last orphaned point to the next contour's first
        // point is a stray diagonal across the glyph. CID-keyed CFF charstrings
        // emit single-point contours (a degenerate hint stub) between real ones.
        if self.current.len() > 1 {
            self.contours.push(std::mem::take(&mut self.current));
        } else {
            self.current.clear();
        }
    }
}

impl ttf_parser::OutlineBuilder for OutlineBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish_contour();
        self.current.push(self.point(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.current.push(self.point(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let Some(&start) = self.current.last() else {
            return;
        };
        let control = self.point(x1, y1);
        let end = self.point(x, y);
        for step in 1..=8 {
            let t = f64::from(step) / 8.0;
            let u = 1.0 - t;
            self.current.push(Point::new(
                u * u * start.x + 2.0 * u * t * control.x + t * t * end.x,
                u * u * start.y + 2.0 * u * t * control.y + t * t * end.y,
            ));
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let Some(&start) = self.current.last() else {
            return;
        };
        let c1 = self.point(x1, y1);
        let c2 = self.point(x2, y2);
        let end = self.point(x, y);
        for step in 1..=12 {
            let t = f64::from(step) / 12.0;
            let u = 1.0 - t;
            self.current.push(Point::new(
                u * u * u * start.x
                    + 3.0 * u * u * t * c1.x
                    + 3.0 * u * t * t * c2.x
                    + t * t * t * end.x,
                u * u * u * start.y
                    + 3.0 * u * u * t * c1.y
                    + 3.0 * u * t * t * c2.y
                    + t * t * t * end.y,
            ));
        }
    }

    fn close(&mut self) {
        self.finish_contour();
    }
}

#[cfg(test)]
mod tests {
    use super::{Font, OutlineBuilder};
    use pdf2::Encoding;
    use ttf_parser::OutlineBuilder as _;

    /// A CID-keyed CFF charstring can emit a single-point contour (a degenerate
    /// hint stub) between real ones. `finish_contour` must drop it rather than
    /// leave its point in `current`, or the next contour's first point is joined
    /// to it by a stray diagonal across the glyph — the artifact the demo's CFF
    /// sample showed before this was fixed.
    #[test]
    fn a_single_point_contour_does_not_merge_into_the_next() {
        let mut builder = OutlineBuilder::new(1000.0);
        // ttf-parser's callback shape for the demo font's `o`: a lone point,
        // then a real contour that begins with its own move_to.
        builder.move_to(40.0, 0.0);
        builder.move_to(485.0, 237.0);
        builder.line_to(485.0, 162.0);
        builder.close();
        assert_eq!(
            builder.contours.len(),
            1,
            "the lone point is dropped, not spliced onto the real contour"
        );
        let contour = &builder.contours[0];
        assert_eq!(contour.len(), 2, "only the real contour's points remain");
        assert_eq!(contour[0].x, 0.485, "the contour starts at its own point");
        assert_eq!(contour[0].y, 0.237);
    }

    #[test]
    fn the_builtin_font_draws_letters_as_ink() {
        let font = Font::builtin(Encoding::standard());
        let glyph = font.glyph(b'H').expect("H");
        assert!(!glyph.contours.is_empty());
        assert!((glyph.advance - 0.6667).abs() < 1e-3);
        // Every contour is a rectangle inside the glyph box.
        for contour in &glyph.contours {
            assert_eq!(contour.len(), 4);
            for point in contour {
                assert!(point.x >= 0.0 && point.x <= 6.0 / 9.0 + 1e-9);
                assert!(point.y >= 0.0 && point.y <= 7.0 / 9.0 + 1e-9);
            }
        }
    }

    #[test]
    fn the_builtin_font_is_blank_for_space() {
        let font = Font::builtin(Encoding::standard());
        let glyph = font.glyph(b' ').expect("space");
        assert!(glyph.contours.is_empty());
        assert!(glyph.advance > 0.0);
    }

    #[test]
    fn glyph_ids_are_selected_directly_for_composite_fonts() {
        let font = Font::builtin(Encoding::standard());
        assert!(
            font.glyph_by_id(1).is_none(),
            "the bitmap alphabet has no glyph ids"
        );
    }

    #[test]
    fn a_broken_font_program_is_rejected() {
        assert!(Font::true_type(Encoding::standard(), vec![0, 1, 2, 3]).is_none());
        assert!(Font::true_type(Encoding::standard(), Vec::new()).is_none());
    }

    #[test]
    fn accented_latin_composes_instead_of_drawing_notdef() {
        let font = Font::builtin(Encoding::win_ansi());
        // code, the ASCII base the accent is composed onto, and the number of
        // mark cells the accent contributes.
        for (code, base, marks) in [
            (0xE9_u8, b'E', 3), // é, acute
            (0xF1, b'N', 3),    // ñ, tilde
            (0xFC, b'U', 2),    // ü, diaeresis
            (0xE7, b'C', 3),    // ç, cedilla
            (0xE5, b'A', 4),    // å, ring
            (0xE2, b'A', 3),    // â, circumflex
        ] {
            let glyph = font.glyph(code).expect("a composed glyph");
            let plain = font.glyph(base).expect("the base letter");
            assert_eq!(
                glyph.contours.len(),
                plain.contours.len() + marks,
                "{} on {}",
                code as char,
                base as char
            );
            assert_ne!(glyph.contours, plain.contours);
        }
        // Anything the table does not name still falls back to .notdef, and
        // that is a hollow box, not a panic.
        let other = font.glyph(0xA4).expect("undefined code");
        assert_eq!(other.contours.len(), 20, "the notdef box");
    }

    #[test]
    fn marks_sit_outside_the_glyph_box_and_cedillas_below_the_baseline() {
        let font = Font::builtin(Encoding::win_ansi());
        let acute = font.glyph(0xE9).expect("é");
        let top = acute
            .contours
            .iter()
            .flatten()
            .fold(f64::MIN, |max, point| max.max(point.y));
        assert!((7.0 / 9.0..=1.0).contains(&top), "accent tops out at {top}");
        let cedilla = font.glyph(0xE7).expect("ç");
        let bottom = cedilla
            .contours
            .iter()
            .flatten()
            .fold(f64::MAX, |min, point| min.min(point.y));
        assert!(bottom < 0.0, "the cedilla hangs to {bottom}");
    }

    #[test]
    fn unknown_characters_become_the_notdef_box() {
        let font = Font::builtin(Encoding::standard());
        // 0xA4 is undefined in StandardEncoding, so there is no glyph at all.
        assert!(font.glyph(0xA4).is_none());
        // A mapped but unpatterned character gets the notdef box, not a panic.
        let glyph = font.glyph(b'@').expect("@");
        assert_eq!(
            glyph.contours.len(),
            20,
            "the notdef box is a hollow 5×7 frame"
        );
    }
}

#[cfg(test)]
mod cff_tests {
    use super::{
        Font, cff_font_matrix, cff_layout, top_dict_font_matrix, top_dict_operator, wrap_cff,
    };

    /// A three-glyph bare CFF built by hand: header, one-entry Name INDEX, a Top
    /// DICT pointing at its CharStrings, empty String and Global Subr INDEXes,
    /// and three empty charstrings (`endchar`).
    fn synthetic_cff() -> Vec<u8> {
        let mut cff = vec![1, 0, 4, 4];
        // Name INDEX: one entry, "A".
        cff.extend_from_slice(&[0, 1, 1, 1, 2, b'A']);
        // Top DICT INDEX: one entry of 6 bytes, CharStrings at offset 25.
        cff.extend_from_slice(&[0, 1, 1, 1, 7]);
        cff.extend_from_slice(&[29, 0, 0, 0, 25, 17]);
        // String INDEX and Global Subr INDEX: both empty.
        cff.extend_from_slice(&[0, 0]);
        cff.extend_from_slice(&[0, 0]);
        assert_eq!(cff.len(), 25, "the CharStrings offset above");
        // CharStrings INDEX: three entries, all empty.
        cff.extend_from_slice(&[0, 3, 1, 1, 1, 1, 1]);
        cff
    }

    #[test]
    fn a_bare_cff_becomes_a_face_ttf_parser_reads() {
        let cff = synthetic_cff();
        let (charset_at, glyphs) = cff_layout(&cff).expect("layout");
        assert_eq!((charset_at, glyphs), (0, 3), "predefined charset, 3 glyphs");
        let wrapped = wrap_cff(&cff, glyphs).expect("wrap");
        let face = ttf_parser::Face::parse(&wrapped, 0).expect("parse the wrapper");
        assert_eq!(face.number_of_glyphs(), 3);
        assert_eq!(face.units_per_em(), 1000);
        assert!(Font::cff(pdf2::Encoding::standard(), cff).is_some());
    }

    #[test]
    fn a_program_without_charstrings_is_refused() {
        // The same file with its Top DICT truncated: no CharStrings operator.
        let cff = synthetic_cff();
        assert!(cff_layout(&cff[..8]).is_none());
        assert!(Font::cff(pdf2::Encoding::standard(), vec![0, 1]).is_none());
    }

    #[test]
    fn the_font_matrix_uses_real_operands_and_defaults_to_0_001() {
        let dict = [
            0x1e, 0x0a, 0x00, 0x04, 0x88, 0x3f, 0x8b, 0x8b, 0x1e, 0x0a, 0x00, 0x04, 0x88, 0x3f,
            0x8b, 0x8b, 12, 7,
        ];
        let matrix = top_dict_font_matrix(&dict).expect("matrix");
        assert!((matrix[0] - 0.0004883).abs() < 1e-9, "{matrix:?}");
        assert_eq!(matrix[1], 0.0);
        assert!((matrix[3] - 0.0004883).abs() < 1e-9, "{matrix:?}");
        let default = cff_font_matrix(&synthetic_cff());
        assert!((default[0] - 0.001).abs() < 1e-9, "{default:?}");
        let mut builder = super::OutlineBuilder::with_matrix(matrix);
        use ttf_parser::OutlineBuilder as _;
        builder.move_to(2048.0, 0.0);
        builder.line_to(2048.0, 2048.0);
        builder.close();
        let contour = &builder.contours[0];
        assert!((contour[0].x - 1.0).abs() < 1e-3, "{contour:?}");
        assert!((contour[1].y - 1.0).abs() < 1e-3, "{contour:?}");
    }

    #[test]
    fn the_top_dict_operator_reader_handles_each_number_encoding() {
        // 29 = 32-bit integer, 28 = 16-bit, 32..=246 = byte - 139.
        assert_eq!(top_dict_operator(&[29, 0, 0, 1, 0, 17], 17), Some(256));
        assert_eq!(top_dict_operator(&[28, 1, 0, 17], 17), Some(256));
        assert_eq!(top_dict_operator(&[139 + 42, 17], 17), Some(42));
        // 251..=254 encode negative numbers, which no offset may be.
        assert_eq!(top_dict_operator(&[251, 0, 17], 17), None);
        assert_eq!(
            top_dict_operator(&[29, 0, 0, 0, 9], 17),
            None,
            "no operator"
        );
    }
}

#[cfg(test)]
mod cache_tests {
    use super::Font;
    use pdf2::Encoding;

    fn subset_font() -> Vec<u8> {
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/CrimsonText-Regular-subset.ttf"
        ))
        .expect("the committed subset font")
    }

    #[test]
    fn a_glyph_looked_up_twice_is_the_same_outline() {
        let font = Font::true_type(Encoding::standard(), subset_font()).expect("font");
        let first = font.glyph(b'A').expect("A");
        let second = font.glyph(b'A').expect("A");
        assert_eq!(first, second, "the cache returns what the parser did");
        assert!(!first.contours.is_empty(), "A is a drawn glyph");
        assert!(first.advance > 0.0);
        // A different code is a different glyph, not a cache collision.
        let b = font.glyph(b'B').expect("B");
        assert_ne!(first, b);
    }

    #[test]
    fn the_cache_is_shared_by_clones_and_survives_them() {
        let font = Font::true_type(Encoding::standard(), subset_font()).expect("font");
        let clone = font.clone();
        let from_original = font.glyph(b'C').expect("C");
        let from_clone = clone.glyph(b'C').expect("C");
        assert_eq!(from_original, from_clone);
    }

    #[test]
    fn a_program_with_a_cmap_answers_the_question_honestly() {
        let with_cmap = Font::true_type(Encoding::standard(), subset_font()).expect("font");
        assert!(with_cmap.has_character_map());
        assert!(with_cmap.glyph(b'Z').is_some(), "the subset carries Z");
        assert!(
            with_cmap.glyph(0x00).is_none(),
            "an unmapped code has no glyph"
        );
    }

    /// The committed OFL subset, so a `cmap` can be rewritten without a new binary.
    fn fixture_font() -> Vec<u8> {
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/fonts/CrimsonText-Regular-subset.ttf"
        ))
        .expect("the committed subset font")
    }

    /// Rewrite a program's `cmap` so it holds exactly one format-0 subtable of the
    /// given platform and encoding, mapping `A` to the glyph the original Unicode
    /// map chose. The table only ever shrinks, so the directory stays valid.
    fn with_one_subtable(program: &[u8], platform: u16, encoding: u16) -> Vec<u8> {
        let mut data = program.to_vec();
        let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        let mut cmap = None;
        for index in 0..tables {
            let record = 12 + index * 16;
            if &data[record..record + 4] == b"cmap" {
                let offset = u32::from_be_bytes([
                    data[record + 8],
                    data[record + 9],
                    data[record + 10],
                    data[record + 11],
                ]) as usize;
                let length = u32::from_be_bytes([
                    data[record + 12],
                    data[record + 13],
                    data[record + 14],
                    data[record + 15],
                ]) as usize;
                // The glyph the font's own Unicode map gives `A`.
                let face = ttf_parser::Face::parse(program, 0).expect("a parsable subset");
                let glyph = face.glyph_index('A').expect("the subset maps A").0;
                cmap = Some((offset, length, glyph));
            }
        }
        let (offset, length, glyph) = cmap.expect("a cmap table");
        assert!(
            length >= 274,
            "the table has room for a 262-byte format 0 subtable"
        );
        // version, one subtable, its record, then a format 0 subtable of 256 codes.
        let mut table = vec![0_u8; 274];
        table[2..4].copy_from_slice(&1_u16.to_be_bytes());
        table[4..6].copy_from_slice(&platform.to_be_bytes());
        table[6..8].copy_from_slice(&encoding.to_be_bytes());
        table[8..12].copy_from_slice(&12_u32.to_be_bytes());
        table[14..16].copy_from_slice(&262_u16.to_be_bytes());
        table[18 + usize::from(b'A')] = u8::try_from(glyph).expect("a glyph id under 256");
        data[offset..offset + 274].copy_from_slice(&table);
        data
    }

    #[test]
    fn a_macintosh_only_cmap_is_consulted_by_the_code() {
        // The CV that started this: `/TT1`'s program has one `(1,0)` subtable, and a
        // Unicode-only lookup found nothing in it, so every glyph drew air with no
        // report. The code is the Mac Roman byte, so the subtable answers directly.
        let font = Font::true_type(
            Encoding::from_name(b"MacRomanEncoding"),
            with_one_subtable(&fixture_font(), 1, 0),
        )
        .expect("the patched subset loads");
        assert!(font.has_character_map(), "a (1,0) subtable is usable");
        let glyph = font
            .glyph(b'A')
            .expect("A reaches its glyph through the Mac map");
        assert!(!glyph.contours.is_empty(), "and the glyph has an outline");
    }

    #[test]
    fn a_cmap_no_reader_can_consult_is_reported_as_such() {
        // `(3,2)` is neither Unicode nor Macintosh Roman: nothing can be decoded, and
        // the caller reports `font:TrueType-without-cmap` instead of a blank page.
        let font = Font::true_type(
            Encoding::standard(),
            with_one_subtable(&fixture_font(), 3, 2),
        )
        .expect("the patched subset loads");
        assert!(!font.has_character_map());
        assert!(font.glyph(b'A').is_none());
    }

    /// Rewrite the `(1,0)` subtable so an undefined Mac Roman code — 0x7F —
    /// maps to the glyph the Unicode map gives `A`. The PDF encoding
    /// (`MacRomanEncoding`) does not name that code, so the only way to reach
    /// the glyph is the font's own Mac Roman map, by code.
    fn with_mac_ligature_code(program: &[u8], code: u8) -> Vec<u8> {
        let mut data = with_one_subtable(program, 1, 0);
        let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        for index in 0..tables {
            let record = 12 + index * 16;
            if &data[record..record + 4] != b"cmap" {
                continue;
            }
            let offset = u32::from_be_bytes([
                data[record + 8],
                data[record + 9],
                data[record + 10],
                data[record + 11],
            ]) as usize;
            // The format 0 subtable's 256-byte map starts at offset 18 within the
            // table header; put the glyph `A` resolved to at this code.
            let face = ttf_parser::Face::parse(program, 0).expect("a parsable subset");
            let glyph = face.glyph_index('A').expect("the subset maps A").0;
            data[offset + 18 + usize::from(code)] =
                u8::try_from(glyph).expect("a glyph id under 256");
        }
        data
    }

    #[test]
    fn a_code_the_encoding_does_not_name_still_reaches_its_glyph() {
        // Some writers put a glyph at a code the PDF encoding does not name;
        // the font's Mac Roman `cmap` still maps that code to a glyph. The
        // encoding's `None` must not short-circuit the Mac map lookup.
        let font = Font::true_type(
            Encoding::from_name(b"MacRomanEncoding"),
            with_mac_ligature_code(&fixture_font(), 0x7f),
        )
        .expect("the patched subset loads");
        assert!(
            font.character(0x7f).is_none(),
            "the encoding does not name 0x7f"
        );
        let glyph = font
            .glyph(0x7f)
            .expect("0x7f reaches its glyph through the Mac Roman map");
        assert!(!glyph.contours.is_empty(), "and the glyph has an outline");
        // A code neither the encoding nor the map names is still no glyph.
        assert!(font.glyph(0x01).is_none());
    }

    #[test]
    fn standard14_faces_draw_outlines_with_proportional_advances() {
        let font = Font::base14(Encoding::win_ansi(), b"Helvetica").expect("Helvetica face");
        let a = font.glyph(b'A').expect("A has an outline");
        let i = font.glyph(b'i').expect("i has an outline");
        assert!(!a.contours.is_empty() && !i.contours.is_empty());
        assert!(
            i.advance < a.advance,
            "the face is proportional: i {} vs A {}",
            i.advance,
            a.advance
        );
        assert!(Font::base14(Encoding::win_ansi(), b"Times-BoldItalic").is_some());
        assert!(Font::base14(Encoding::win_ansi(), b"Courier").is_some());
        assert!(Font::base14(Encoding::win_ansi(), b"ABCDEF+Helvetica").is_some());
        assert!(Font::base14(Encoding::win_ansi(), b"Symbol").is_none());
        assert!(super::is_standard14_symbol(b"ZapfDingbats"));
    }
}
