//! `/ExtGState` font selection (Table 58) and soft-mask options (11.6.5.2).
//!
//! Kept beside the walker so the main content loop stays under the line gate.

use super::*;

/// The `/Font` resource named `name`. A direct resource dictionary is borrowed;
/// an indirect one is opened through `with_object` so only the named entry is
/// cloned, not the whole dictionary.
pub(super) fn load_font_resource(
    walker: &mut Walker<'_>,
    resources: &Rc<Dictionary>,
    name: &[u8],
) -> Option<LoadedFont> {
    match resources.get(b"Font")? {
        Object::Dictionary(fonts) => load_font_object(walker, fonts.get(name)?),
        Object::Reference(id) => {
            let entry = walker
                .document
                .with_object(*id, |object| match object {
                    Object::Dictionary(fonts) => Ok(fonts.get(name).cloned()),
                    _ => Ok(None),
                })
                .ok()??;
            load_font_object(walker, &entry)
        }
        _ => None,
    }
}

/// Borrow the dictionary `entry` names. A direct dictionary is handed back
/// as-is; an indirect reference is resolved into `resolved` so the caller can
/// keep reading it without another clone. Resolution errors propagate.
pub(super) fn font_dictionary<'a>(
    document: &Document,
    entry: &'a Object,
    resolved: &'a mut Option<Object>,
) -> crate::Result<Option<&'a Dictionary>> {
    match entry {
        Object::Dictionary(font) => Ok(Some(font)),
        Object::Reference(id) => {
            *resolved = Some(document.get_object(*id)?);
            Ok(match resolved.as_ref() {
                Some(Object::Dictionary(font)) => Some(font),
                _ => None,
            })
        }
        _ => Ok(None),
    }
}

/// Borrow a font field that is an array: a direct array is read in place and
/// an indirect one is resolved into `resolved`.
pub(super) fn font_array<'a>(
    document: &Document,
    object: Option<&'a Object>,
    resolved: &'a mut Option<Object>,
) -> Option<&'a [Object]> {
    match object? {
        Object::Array(items) => Some(items),
        value => {
            *resolved = Some(resolve(document, Some(value)).ok()?);
            match resolved.as_ref()? {
                Object::Array(items) => Some(items),
                _ => None,
            }
        }
    }
}

/// Borrow a font field that is a name: a direct name is read in place and an
/// indirect one is resolved into `resolved`. Resolution errors propagate.
pub(super) fn font_name<'a>(
    document: &Document,
    object: Option<&'a Object>,
    resolved: &'a mut Option<Object>,
) -> crate::Result<Option<&'a [u8]>> {
    match object {
        None => Ok(None),
        Some(Object::Name(name)) => Ok(Some(name)),
        Some(Object::Reference(id)) => {
            *resolved = Some(document.get_object(*id)?);
            Ok(resolved.as_ref().and_then(Object::as_name))
        }
        Some(_) => Ok(None),
    }
}

/// Read a simple font's `/Encoding` dictionary, borrowing direct fields rather
/// than cloning them on every load.
pub(super) fn encoding_dict(document: &Document, dict: &Dictionary) -> Encoding {
    let mut encoding = match dict.get(b"BaseEncoding") {
        Some(Object::Name(name)) => Encoding::from_name(name),
        Some(base) => match resolve(document, Some(base)) {
            Ok(Object::Name(name)) => Encoding::from_name(&name),
            _ => Encoding::standard(),
        },
        None => Encoding::standard(),
    };
    if let Some(differences) = dict.get(b"Differences") {
        let mut resolved = None;
        if let Some(items) = font_array(document, Some(differences), &mut resolved) {
            let _ = encoding.apply_differences(items);
        }
    }
    encoding
}

/// Load and cache a font entry, reporting any family note once.
pub(super) fn load_font_object(walker: &mut Walker<'_>, entry: &Object) -> Option<LoadedFont> {
    let key = match entry {
        Object::Reference(id) => Some(*id),
        _ => None,
    };
    if let Some(id) = key
        && let Some(cached) = walker.fonts.get(&id)
    {
        return cached.clone();
    }
    let loaded = walker.font_entry_object(entry);
    if let Some(note) = loaded.as_ref().and_then(|loaded| loaded.note) {
        walker.report.note(note.as_bytes());
    }
    if let Some(id) = key {
        walker.fonts.insert(id, loaded.clone());
    }
    loaded
}

impl Walker<'_> {
    /// Resolve one `/ExtGState` parameter value (`Table 58`). Entries may be
    /// indirect objects like any dictionary value; a null resolves as absent.
    pub(super) fn gstate_value(
        &self,
        dict: &Dictionary,
        key: &[u8],
    ) -> crate::Result<Option<Object>> {
        let Some(value) = dict.get(key) else {
            return Ok(None);
        };
        match resolve(self.document, Some(value))? {
            Object::Null => Ok(None),
            other => Ok(Some(other)),
        }
    }

    /// Resolve an `/ExtGState /D` dash entry, including indirect arrays and
    /// entries, into a [`Dash`] (`Table 58`).
    pub(super) fn gstate_dash(&self, dict: &Dictionary) -> crate::Result<Option<Dash>> {
        let Some(value) = self.gstate_value(dict, b"D")? else {
            return Ok(None);
        };
        let Object::Array(items) = value else {
            return Ok(None);
        };
        let pattern_value = items.first().cloned().unwrap_or(Object::Null);
        let Ok(Object::Array(pattern)) = resolve(self.document, Some(&pattern_value)) else {
            return Ok(None);
        };
        let pattern: Vec<f64> = pattern
            .iter()
            .filter_map(|item| {
                resolve(self.document, Some(item))
                    .ok()
                    .and_then(|resolved| resolved.as_real())
            })
            .collect();
        let phase_value = items.get(1).cloned().unwrap_or(Object::Null);
        let phase = resolve(self.document, Some(&phase_value))
            .ok()
            .and_then(|resolved| resolved.as_real())
            .unwrap_or(0.0);
        Ok(Some(Dash { pattern, phase }))
    }

    /// Apply `/ExtGState /Font` (`[font size]`, Table 58). Returns `false` for a
    /// malformed entry so the caller keeps the `gs` report.
    pub(super) fn apply_gstate_font(&mut self, value: &Object) -> crate::Result<bool> {
        let Object::Array(items) = resolve(self.document, Some(value))? else {
            return Ok(false);
        };
        let size_object = match items.get(1) {
            Some(Object::Reference(id)) => self.document.get_object(*id)?,
            Some(other) => other.clone(),
            None => return Ok(false),
        };
        let Some(size) = size_object.as_real() else {
            return Ok(false);
        };
        if !size.is_finite() {
            return Ok(false);
        }
        let entry = items.first().cloned().unwrap_or(Object::Null);
        let loaded = load_font_object(self, &entry);
        self.state.font_size = size;
        self.state.font = loaded.as_ref().and_then(|loaded| loaded.font.clone());
        self.state.widths = loaded.as_ref().and_then(|loaded| loaded.widths.clone());
        self.state.cid = loaded.as_ref().and_then(|loaded| loaded.cid.clone());
        self.state.type3 = loaded.as_ref().and_then(|loaded| loaded.type3.clone());
        self.state.kern = loaded.as_ref().and_then(|loaded| loaded.kern.clone());
        Ok(true)
    }
}

/// Read `/ExtGState /BM`. `Ok(None)` is a null entry, which Table 58 and
/// 7.3.9 make equivalent to an absent one; `Ok(Some(mode))` is the chosen
/// mode (`Some(Multiply)` for `[ /Bogus /Multiply ]`, following indirect
/// entries), and `Ok(Some(None))` is a value this renderer cannot honour.
pub(super) fn ext_gstate_blend_mode(
    document: &Document,
    value: &Object,
) -> crate::Result<Option<Option<BlendMode>>> {
    let resolved = resolve(document, Some(value))?;
    let mode = match &resolved {
        Object::Null => return Ok(None),
        Object::Name(name) => BlendMode::from_name(name.as_slice()),
        Object::Array(items) => items
            .iter()
            .take(4096)
            .filter_map(|item| resolve_ref(document, item))
            .filter_map(|item| item.as_name().and_then(BlendMode::from_name))
            .next(),
        _ => None,
    };
    Ok(Some(mode))
}

/// Resolve `/SMask /S`, defaulting to `/Luminosity` when absent or null.
/// `None` marks a non-name value so the state keeps its `gs` report.
pub(super) fn soft_mask_kind(
    document: &Document,
    mask: &Dictionary,
) -> crate::Result<Option<Vec<u8>>> {
    let Some(value) = mask.get(b"S") else {
        return Ok(Some(b"Luminosity".to_vec()));
    };
    Ok(match resolve(document, Some(value))? {
        Object::Null => Some(b"Luminosity".to_vec()),
        Object::Name(name) => Some(name.to_vec()),
        _ => None,
    })
}

/// The `/SMask /BC` backdrop colour, black when absent. `None` marks a
/// malformed array so the state keeps its `gs` report. Entries may be indirect
/// (7.3.9), and `/BC null` is absent.
pub(super) fn soft_mask_backdrop(
    document: &Document,
    mask: &Dictionary,
    alpha: bool,
) -> Option<Color> {
    if alpha {
        return Some(Color::BLACK);
    }
    let Some(bc) = mask.get(b"BC") else {
        return Some(Color::BLACK);
    };
    let items = match resolve(document, Some(bc)).ok()? {
        Object::Null => return Some(Color::BLACK),
        Object::Array(items) => items,
        _ => return None,
    };
    if items.len() > 4 {
        return None;
    }
    let mut values = Vec::with_capacity(items.len());
    for item in &items {
        values.push(resolve(document, Some(item)).ok()?.as_real()?);
    }
    match values.as_slice() {
        [gray] => Some(Color::rgb(*gray, *gray, *gray)),
        [r, g, b] => Some(Color::rgb(*r, *g, *b)),
        [c, m, y, k] => Some(Color::from_cmyk(*c, *m, *y, *k)),
        _ => None,
    }
}

/// `/SMask /TR`: `Some(None)` is identity, `Some(Some(f))` a transfer
/// function, `None` a malformed or non-single-output function.
pub(super) fn soft_mask_transfer(
    document: &Document,
    mask: &Dictionary,
) -> Option<Option<crate::function::Function>> {
    let Some(value) = mask.get(b"TR") else {
        return Some(None);
    };
    let mut object = value.clone();
    for _ in 0..32 {
        match object {
            Object::Reference(id) => object = document.get_object(id).ok()?,
            other => {
                object = other;
                break;
            }
        }
    }
    match &object {
        Object::Null => return Some(None),
        Object::Name(name) => return (*name == b"Identity").then_some(None),
        _ => {}
    }
    let function = crate::function::Function::parse(document, &object).ok()?;
    if function.eval(&[0.0]).len() != 1 {
        return None;
    }
    Some(Some(function))
}

/// Multiply a soft mask's coverage by the group's alpha or luminosity,
/// applying `/TR` to each byte value.
pub(super) fn multiply_soft_mask(
    mask: &mut ClipMask,
    alpha: bool,
    group: &Canvas,
    transfer: Option<&crate::function::Function>,
) {
    let Some(function) = transfer else {
        if alpha {
            mask.multiply_alpha(group);
        } else {
            mask.multiply_luminosity(group);
        }
        return;
    };
    // A `/TR` function maps one byte to one byte, so every pixel can look up
    // the same 256-entry table instead of evaluating the function again.
    let mut scratch = crate::function::EvalScratch::default();
    let mut out = Vec::new();
    let mut table = [0_u8; 256];
    for (word, slot) in table.iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        function.eval_into_scratch(&[word as f64 / 255.0], &mut out, &mut scratch);
        *slot = crate::canvas::component_to_byte(out.first().copied().unwrap_or(0.0));
    }
    let map = |byte: u8| -> u8 { table[usize::from(byte)] };
    if alpha {
        mask.multiply_alpha_mapped(group, map);
    } else {
        mask.multiply_luminosity_mapped(group, map);
    }
}
