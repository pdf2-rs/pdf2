//! Type 0 encoding selection: Identity, embedded CMaps and predefined CMaps.

use std::rc::Rc;

use pdf2::{
    DecodedCodes, Dictionary, Document, EncodingCMap, Object, PredefinedCMap, PredefinedCMapCodes,
};

/// A composite font's character-code decoder and code → CID mapping.
#[derive(Debug, Clone)]
pub(crate) enum CidEncoding {
    Embedded(Rc<EncodingCMap>),
    Predefined(Rc<PredefinedCMap>),
}

impl CidEncoding {
    pub(crate) fn decode<'a>(&'a self, bytes: &'a [u8]) -> Codes<'a> {
        match self {
            Self::Embedded(cmap) => Codes::Embedded(cmap.decode(bytes)),
            Self::Predefined(cmap) => Codes::Predefined(cmap.decode(bytes)),
        }
    }

    pub(crate) fn cid(&self, code: u32, length: u8) -> Option<u32> {
        match self {
            Self::Embedded(cmap) => cmap.cid(code, length),
            Self::Predefined(cmap) => cmap.cid(code, length),
        }
    }

    pub(crate) fn vertical(&self) -> bool {
        match self {
            Self::Embedded(cmap) => cmap.vertical(),
            Self::Predefined(cmap) => cmap.vertical(),
        }
    }
}

/// The two library CMap iterators, without boxing each text run.
pub(crate) enum Codes<'a> {
    Embedded(DecodedCodes<'a>),
    Predefined(PredefinedCMapCodes<'a>),
}

impl Iterator for Codes<'_> {
    type Item = (u32, u8);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Embedded(codes) => codes.next(),
            Self::Predefined(codes) => codes.next(),
        }
    }
}

/// Resolve the font's `/Encoding`, retaining Identity's two-byte fast path.
pub(crate) fn load(
    document: &Document,
    font: &Dictionary,
) -> Result<(Option<Rc<CidEncoding>>, bool), &'static str> {
    match font.get(b"Encoding") {
        Some(Object::Name(name)) => named(name),
        Some(Object::Reference(id)) => match document.get_object(*id) {
            Ok(Object::Name(name)) => named(&name),
            Ok(Object::Stream(_)) => {
                let data = document.stream_data(*id).map_err(|_| "font:Type0-cmap")?;
                embedded(&data).map(|cmap| (Some(cmap), false))
            }
            _ => Err("font:Type0-cmap"),
        },
        Some(Object::Stream(stream)) => {
            let data = document
                .decode_stream(stream)
                .map_err(|_| "font:Type0-cmap")?;
            embedded(&data).map(|cmap| (Some(cmap), false))
        }
        _ => Err("font:Type0-cmap"),
    }
}

fn named(name: &[u8]) -> Result<(Option<Rc<CidEncoding>>, bool), &'static str> {
    match name {
        b"Identity-H" => Ok((None, false)),
        b"Identity-V" => Ok((None, true)),
        _ => {
            let cmap = PredefinedCMap::by_name(name).ok_or("font:Type0-cmap")?;
            if !cmap.has_cid_mappings() {
                return Err("font:Type0-cmap");
            }
            Ok((Some(Rc::new(CidEncoding::Predefined(Rc::new(cmap)))), false))
        }
    }
}

fn embedded(data: &[u8]) -> Result<Rc<CidEncoding>, &'static str> {
    let cmap = EncodingCMap::parse(data).map_err(|_| "font:Type0-cmap")?;
    Ok(Rc::new(CidEncoding::Embedded(Rc::new(cmap))))
}
