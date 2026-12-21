//! PDF 2.0 page metadata and catalog authoring on [`DocumentBuilder`]:
//! page `/Measure` and `/PieceInfo`, catalog `/Requirements`, `/Lang`,
//! `/MarkInfo` and `/OpenAction` (§12.3.2, §12.9, §12.10, §12.11, §14.3.3,
//! §14.5).

use alloc::vec::Vec;

use crate::caps;
use crate::date::PdfDate;
use crate::error::{Error, Result};
use crate::geospatial::{CoordinateSystem, Geospatial};
use crate::measure::Measurement;
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::requirements::DocumentRequirement;

const MAX_ENTRIES: usize = 4096;
const MAX_PIECES: usize = 4096;

fn text_object(value: &str) -> Result<Object> {
    caps::check_text(value)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(value);
    Ok(Object::String(string))
}

fn name_object(value: &str, empty: &'static str) -> Result<Object> {
    if value.is_empty() || value.as_bytes().contains(&0) {
        return Err(Error::malformed(empty));
    }
    if value.len() > caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a name-key string",
            limit: caps::MAX_TEXT_BYTES,
        });
    }
    Ok(Object::name(value))
}

fn measurement_object(measurement: &Measurement) -> Result<Object> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Measure"));
    dict.insert(
        "Subtype",
        name_object(
            &measurement.subtype,
            "a measurement /Subtype must not be empty",
        )?,
    );
    if let Some(ratio) = &measurement.scale_ratio {
        dict.insert("R", text_object(ratio)?);
    }
    Ok(Object::Dictionary(dict))
}

fn number_array(values: &[f64]) -> Result<Object> {
    if values.len() > MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "geospatial array entries",
            limit: MAX_ENTRIES,
        });
    }
    let mut items = Vec::with_capacity(values.len());
    for &value in values {
        if !value.is_finite() {
            return Err(Error::malformed(
                "geospatial measure numbers must be finite",
            ));
        }
        items.push(Object::Real(value));
    }
    Ok(Object::Array(items))
}

fn coordinate_system_object(system: &CoordinateSystem) -> Result<Object> {
    let mut dict = Dictionary::new();
    if let Some(kind) = &system.kind {
        dict.insert(
            "Type",
            name_object(kind, "a coordinate system /Type must not be empty")?,
        );
    }
    if let Some(epsg) = system.epsg {
        dict.insert("EPSG", Object::Integer(epsg));
    }
    if let Some(wkt) = &system.wkt {
        dict.insert("WKT", text_object(wkt)?);
    }
    Ok(Object::Dictionary(dict))
}

fn geospatial_object(geospatial: &Geospatial) -> Result<Object> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Measure"));
    dict.insert("Subtype", Object::name("GEO"));
    if !geospatial.bounds.is_empty() {
        dict.insert("Bounds", number_array(&geospatial.bounds)?);
    }
    dict.insert("GCS", coordinate_system_object(&geospatial.gcs)?);
    if let Some(dcs) = &geospatial.dcs {
        dict.insert("DCS", coordinate_system_object(dcs)?);
    }
    if !geospatial.pdu.is_empty() {
        if geospatial.pdu.len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "geospatial /PDU entries",
                limit: MAX_ENTRIES,
            });
        }
        let mut items = Vec::with_capacity(geospatial.pdu.len());
        for name in &geospatial.pdu {
            items.push(name_object(
                name,
                "a geospatial /PDU entry must be a non-empty name",
            )?);
        }
        dict.insert("PDU", Object::Array(items));
    }
    dict.insert("GPTS", number_array(&geospatial.gpts)?);
    if !geospatial.lpts.is_empty() {
        dict.insert("LPTS", number_array(&geospatial.lpts)?);
    }
    if let Some(matrix) = &geospatial.pcsm {
        if matrix.len() != 12 {
            return Err(Error::malformed(
                "a geospatial /PCSM matrix must have 12 numbers",
            ));
        }
        dict.insert("PCSM", number_array(matrix)?);
    }
    Ok(Object::Dictionary(dict))
}

fn requirement_object(requirement: &DocumentRequirement) -> Result<Object> {
    let mut dict = Dictionary::new();
    if let Some(kind) = &requirement.requirement_type {
        dict.insert(
            "Type",
            name_object(kind, "a requirement /Type must not be empty")?,
        );
    }
    dict.insert(
        "S",
        name_object(&requirement.subtype, "a /Requirements entry needs /S")?,
    );
    if let Some(version) = &requirement.version {
        dict.insert("V", text_object(version)?);
    }
    if let Some(info) = &requirement.info {
        dict.insert("Info", text_object(info)?);
    }
    Ok(Object::Dictionary(dict))
}

impl super::DocumentBuilder {
    /// Set or clear page `index`'s rectilinear `/Measure` dictionary (§12.9).
    ///
    /// `Some` writes `/Type /Measure`, the item's `/Subtype` name and, when
    /// present, its `/R` scale-ratio text string; `None` removes the page's
    /// `/Measure`. Non-empty names, the 4096-byte text cap and the page index
    /// are validated before the page changes.
    pub fn set_page_measurement(
        &mut self,
        index: usize,
        measurement: Option<&Measurement>,
    ) -> Result<()> {
        match measurement {
            Some(value) => {
                let object = measurement_object(value)?;
                self.page_dictionary_mut(index)?.insert("Measure", object);
                Ok(())
            }
            None => self.clear_page_measurement(index),
        }
    }

    /// Remove page `index`'s `/Measure` dictionary (rectilinear or geospatial).
    pub fn clear_page_measurement(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"Measure");
        Ok(())
    }

    /// Set or clear page `index`'s geospatial `/Measure` dictionary (§12.10).
    ///
    /// `Some` writes `/Type /Measure`, `/Subtype /GEO` and the modeled
    /// `/Bounds`, `/GCS`, `/DCS`, `/PDU`, `/GPTS`, `/LPTS` and `/PCSM`
    /// entries; absent optional fields are omitted. Arrays are capped at 4096
    /// entries, numbers must be finite and `/PCSM` must hold 12 numbers.
    /// `None` removes the page `/Measure` only when its subtype is `/GEO`.
    pub fn set_page_geospatial(
        &mut self,
        index: usize,
        geospatial: Option<&Geospatial>,
    ) -> Result<()> {
        match geospatial {
            Some(value) => {
                let object = geospatial_object(value)?;
                self.page_dictionary_mut(index)?.insert("Measure", object);
                Ok(())
            }
            None => self.clear_page_geospatial(index),
        }
    }

    /// Remove page `index`'s geospatial `/Measure`, preserving other subtypes.
    pub fn clear_page_geospatial(&mut self, index: usize) -> Result<()> {
        let page = self.page_dictionary_mut(index)?;
        let is_geospatial = matches!(
            page.get(b"Measure"),
            Some(Object::Dictionary(measure))
                if matches!(measure.get(b"Subtype"), Some(Object::Name(name)) if name == b"GEO")
        );
        if is_geospatial {
            page.remove(b"Measure");
        }
        Ok(())
    }

    /// Set one application entry in page `index`'s `/PieceInfo` dictionary
    /// (§14.5).
    ///
    /// `application` is the entry's name key; `/LastModified` is written as a
    /// PDF date string when present and `/Private` carries the supplied object
    /// (a stream becomes a fresh indirect object). `None` removes that field.
    /// Other entries and unrelated page keys are preserved; validation runs
    /// before the page changes.
    pub fn set_page_piece(
        &mut self,
        index: usize,
        application: &str,
        last_modified: Option<&PdfDate>,
        private: Option<Object>,
    ) -> Result<()> {
        let key = name_object(
            application,
            "a /PieceInfo application name must not be empty",
        )?;
        let key = match key {
            Object::Name(bytes) => bytes,
            _ => unreachable!(),
        };
        let date = match last_modified {
            Some(date) => {
                let text = date.format();
                PdfDate::parse(&text)?;
                Some(text_object(&text)?)
            }
            None => None,
        };
        let page_id = self
            .page_object_ids()?
            .get(index)
            .copied()
            .ok_or_else(|| Error::malformed("page index is past the last page"))?;
        let mut page = match self.objects.get(&page_id.number) {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => return Err(Error::malformed("the page object is not a dictionary")),
        };
        let mut pieces = match page.get(b"PieceInfo") {
            None | Some(Object::Null) => Dictionary::new(),
            Some(Object::Dictionary(dict)) => dict.clone(),
            Some(_) => return Err(Error::malformed("/PieceInfo must be a dictionary")),
        };
        if pieces.entries().len() > MAX_PIECES {
            return Err(Error::TooMany {
                what: "/PieceInfo entries",
                limit: MAX_PIECES,
            });
        }
        let mut piece = match pieces.get(&key) {
            Some(Object::Dictionary(dict)) => dict.clone(),
            Some(_) => return Err(Error::malformed("a /PieceInfo entry must be a dictionary")),
            None => {
                if pieces.entries().len() >= MAX_PIECES {
                    return Err(Error::TooMany {
                        what: "/PieceInfo entries",
                        limit: MAX_PIECES,
                    });
                }
                Dictionary::new()
            }
        };
        match date {
            Some(value) => {
                piece.insert("LastModified", value);
            }
            None => {
                piece.remove(b"LastModified");
            }
        }
        let private = match private {
            Some(Object::Stream(stream)) => {
                let number = self.add_object(Object::Stream(stream));
                Some(Object::reference(ObjectId::new(number, 0)))
            }
            other => other,
        };
        match private {
            Some(value) => {
                piece.insert("Private", value);
            }
            None => {
                piece.remove(b"Private");
            }
        }
        pieces.insert(key, Object::Dictionary(piece));
        page.insert("PieceInfo", Object::Dictionary(pieces));
        self.objects
            .insert(page_id.number, Object::Dictionary(page));
        Ok(())
    }

    /// Remove one application entry from page `index`'s `/PieceInfo`.
    ///
    /// An absent entry is left untouched; removing the last entry drops
    /// `/PieceInfo` from the page. A malformed `/PieceInfo` or entry and a
    /// bad application name are refused.
    pub fn clear_page_piece(&mut self, index: usize, application: &str) -> Result<()> {
        let key = name_object(
            application,
            "a /PieceInfo application name must not be empty",
        )?;
        let key = match key {
            Object::Name(bytes) => bytes,
            _ => unreachable!(),
        };
        let page_id = self
            .page_object_ids()?
            .get(index)
            .copied()
            .ok_or_else(|| Error::malformed("page index is past the last page"))?;
        let mut page = match self.objects.get(&page_id.number) {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => return Err(Error::malformed("the page object is not a dictionary")),
        };
        let mut pieces = match page.get(b"PieceInfo") {
            None | Some(Object::Null) => return Ok(()),
            Some(Object::Dictionary(dict)) => dict.clone(),
            Some(_) => return Err(Error::malformed("/PieceInfo must be a dictionary")),
        };
        if !matches!(pieces.get(&key), Some(Object::Dictionary(_))) {
            if pieces.get(&key).is_some() {
                return Err(Error::malformed("a /PieceInfo entry must be a dictionary"));
            }
            return Ok(());
        }
        pieces.remove(&key);
        if pieces.entries().is_empty() {
            page.remove(b"PieceInfo");
        } else {
            page.insert("PieceInfo", Object::Dictionary(pieces));
        }
        self.objects
            .insert(page_id.number, Object::Dictionary(page));
        Ok(())
    }

    /// Remove page `index`'s `/PieceInfo` dictionary while preserving other
    /// page entries.
    pub fn clear_page_piece_info(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"PieceInfo");
        Ok(())
    }

    /// Write or clear the catalog's `/Requirements` array (§12.11).
    ///
    /// A non-empty slice writes one requirement dictionary per item in order
    /// (`/Type`, `/S`, optional `/V` and `/Info`); an empty slice removes the
    /// entry. Names must be non-empty, text and names stay within the text
    /// cap, and more than 4096 entries are refused before the catalog changes.
    pub fn set_requirements(&mut self, requirements: &[DocumentRequirement]) -> Result<()> {
        if requirements.len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "/Requirements entries",
                limit: MAX_ENTRIES,
            });
        }
        let mut items = Vec::with_capacity(requirements.len());
        for requirement in requirements {
            items.push(requirement_object(requirement)?);
        }
        if items.is_empty() {
            return self.clear_requirements();
        }
        self.catalog_dictionary_mut()?
            .insert("Requirements", Object::Array(items));
        Ok(())
    }

    /// Remove the catalog's `/Requirements` entry, if present.
    pub fn clear_requirements(&mut self) -> Result<()> {
        self.catalog_dictionary_mut()?.remove(b"Requirements");
        Ok(())
    }

    /// Set or clear the catalog's `/Lang` string (§14.9.2).
    ///
    /// `Some` writes the BCP 47 language tag as a text string; `None` removes
    /// `/Lang`. The text cap is validated before the catalog changes.
    pub fn set_document_language(&mut self, language: Option<&str>) -> Result<()> {
        let catalog = self.catalog_dictionary_mut()?;
        match language {
            Some(tag) => {
                catalog.insert("Lang", text_object(tag)?);
            }
            None => {
                catalog.remove(b"Lang");
            }
        }
        Ok(())
    }

    /// Set or clear the catalog's `/MarkInfo /Marked` flag (§14.7.1).
    ///
    /// `true` writes `/Marked true`; `false` removes the flag and drops an
    /// empty `/MarkInfo` dictionary.
    pub fn set_marked(&mut self, marked: bool) -> Result<()> {
        let catalog = self.catalog_dictionary_mut()?;
        let mut info = match catalog.get(b"MarkInfo") {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => Dictionary::new(),
        };
        if marked {
            info.insert("Marked", Object::Boolean(true));
        } else {
            info.remove(b"Marked");
        }
        if info.entries().is_empty() {
            catalog.remove(b"MarkInfo");
        } else {
            catalog.insert("MarkInfo", Object::Dictionary(info));
        }
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at page `index` with a `/Fit` view
    /// (§12.3.2).
    ///
    /// `index` is zero-based among the pages added so far; an out-of-range
    /// page is refused before the catalog changes.
    pub fn set_open_action_page(&mut self, index: usize) -> Result<()> {
        let page_id = self
            .page_object_ids()?
            .get(index)
            .copied()
            .ok_or_else(|| Error::malformed("page index is past the last page"))?;
        self.catalog_dictionary_mut()?.insert(
            "OpenAction",
            Object::Array(alloc::vec![Object::reference(page_id), Object::name("Fit")]),
        );
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at a `/URI` action (§12.3.2).
    ///
    /// The URI string is validated against the text cap before the catalog
    /// changes.
    pub fn set_open_action_uri(&mut self, uri: &str) -> Result<()> {
        let mut action = Dictionary::new();
        action.insert("S", Object::name("URI"));
        action.insert("URI", text_object(uri)?);
        self.catalog_dictionary_mut()?
            .insert("OpenAction", Object::Dictionary(action));
        Ok(())
    }

    /// Remove the catalog's `/OpenAction` entry, if present.
    pub fn clear_open_action(&mut self) -> Result<()> {
        self.catalog_dictionary_mut()?.remove(b"OpenAction");
        Ok(())
    }
}
