//! Colour-space selection, default colour spaces and Type 3 encodings for the
//! content walker (`8.6.3`, `8.6.5.6`, `8.6.8`, `9.6.5`).

use super::*;

impl Walker<'_> {
    /// The space a device operator names: the current resources'
    /// `/DefaultGray`/`/DefaultRGB`/`/DefaultCMYK` when one is present (8.6.5.6),
    /// otherwise the device space itself.
    pub(super) fn device_space(&self, kind: crate::shading::DeviceKind) -> Space {
        if let Some(space) = self.resources.as_deref().and_then(|resources| {
            crate::shading::default_device_space(self.document, resources, kind)
        }) {
            return space;
        }
        #[cfg(feature = "icc")]
        {
            let output_space = match kind {
                crate::shading::DeviceKind::Gray => crate::icc::Space::Gray,
                crate::shading::DeviceKind::Rgb => crate::icc::Space::Rgb,
                crate::shading::DeviceKind::Cmyk => crate::icc::Space::Cmyk,
            };
            if let Some(profile) = self.output_intents.resolve(self.document, output_space) {
                return Space::Icc(profile);
            }
            #[cfg(feature = "icc-default-cmyk")]
            if kind == crate::shading::DeviceKind::Cmyk
                && let Some(profile) = self.cmyk_fallback()
            {
                return Space::Icc(profile);
            }
        }
        kind.space()
    }

    #[cfg(feature = "icc")]
    pub(super) fn output_profiles(&self) -> [Option<pdf2::ObjectId>; 3] {
        [
            self.output_intents
                .resolve_id(self.document, crate::icc::Space::Gray),
            self.output_intents
                .resolve_id(self.document, crate::icc::Space::Rgb),
            self.output_intents
                .resolve_id(self.document, crate::icc::Space::Cmyk),
        ]
    }

    #[cfg(not(feature = "icc"))]
    pub(super) fn output_profiles(&self) -> [Option<pdf2::ObjectId>; 3] {
        [None, None, None]
    }

    /// The object-less bundled CMYK profile, only when neither an explicit
    /// `/DefaultCMYK` nor a catalog CMYK output intent takes precedence.
    pub(super) fn cmyk_fallback(&self) -> crate::shading::CmykFallback {
        #[cfg(feature = "icc-default-cmyk")]
        {
            if self.resources.as_deref().is_some_and(|resources| {
                crate::shading::has_default_colour_space(
                    self.document,
                    resources,
                    crate::shading::DeviceKind::Cmyk,
                )
            }) || self
                .output_intents
                .resolve(self.document, crate::icc::Space::Cmyk)
                .is_some()
            {
                return None;
            }
            crate::icc::bundled_cmyk()
        }
        #[cfg(not(feature = "icc-default-cmyk"))]
        {
            None
        }
    }

    /// The selected DeviceCMYK space for a header-only JPX image. Dictionary
    /// `/ColorSpace`, when present, still takes precedence in the decoder.
    pub(super) fn selected_jpx_cmyk(&self, stream: &pdf2::Stream) -> Option<Space> {
        #[cfg(feature = "icc-default-cmyk")]
        {
            if crate::image::is_jpx(stream.dict()) {
                Some(self.device_space(crate::shading::DeviceKind::Cmyk))
            } else {
                None
            }
        }
        #[cfg(not(feature = "icc-default-cmyk"))]
        {
            let _ = stream;
            None
        }
    }

    pub(super) fn remap_colour_space(
        &self,
        resources: Option<&Dictionary>,
        object: &Object,
    ) -> crate::Result<Object> {
        crate::shading::remap_device_space_with_profiles(
            self.document,
            resources,
            object,
            &self.output_profiles(),
        )
    }

    /// An image stream whose `/ColorSpace` names a device space remapped by
    /// the current resources (`8.6.5.6`), as a copy carrying the replaced
    /// dictionary; `None` when no default colour space is in play.
    pub(super) fn remapped_image_stream(
        &self,
        stream: &pdf2::Stream,
    ) -> crate::Result<Option<pdf2::Stream>> {
        let resources = self.resources.as_deref();
        let output_profiles = self.output_profiles();
        if output_profiles.iter().all(Option::is_none)
            && !resources.is_some_and(|resources| {
                crate::shading::has_default_colour_spaces(self.document, resources)
            })
        {
            return Ok(None);
        }
        let Some(colour_space) = stream.dict().get(b"ColorSpace") else {
            return Ok(None);
        };
        let remapped = crate::shading::remap_device_space_with_profiles(
            self.document,
            resources,
            colour_space,
            &output_profiles,
        )?;
        let mut dict = stream.dict().clone();
        dict.insert(b"ColorSpace".to_vec(), remapped);
        Ok(Some(pdf2::Stream::new(dict, stream.data().to_vec())))
    }

    /// `cs`/`CS`: select a colour space from the page's `/ColorSpace` resources,
    /// or a device/`Pattern` space named directly (8.6.8 Table 74), and set the
    /// current colour to that space's initial value.
    pub(super) fn select_colour_space(&mut self, name: &[u8], stroke: bool) -> crate::Result<()> {
        if stroke {
            self.state.stroke_pattern = None;
        } else {
            self.state.pattern = None;
        }
        // The device space names and Pattern always identify their spaces
        // directly (8.6.8 Table 74); they never look in /ColorSpace resources.
        if matches!(name, b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK")
            && let Some(kind) = crate::shading::DeviceKind::of_name(name)
        {
            let space = self.device_space(kind);
            let colour = crate::shading::initial_device_colour(Some(kind), &space);
            if stroke {
                self.state.stroke_space = Some(space);
                self.state.stroke = colour;
            } else {
                self.state.space = Some(space);
                self.state.fill = colour;
            }
            return Ok(());
        }
        if name == b"Pattern" {
            // The initial colour of a Pattern space paints nothing (Table 74).
            if stroke {
                self.state.stroke_space = Some(Space::Pattern);
                self.state.stroke = Color::BLACK;
            } else {
                self.state.space = Some(Space::Pattern);
                self.state.fill = Color::BLACK;
            }
            return Ok(());
        }
        let Some(resources) = self.resources.clone() else {
            return Ok(());
        };
        let Some(entry) = resources.get(b"ColorSpace").cloned() else {
            return Ok(());
        };
        let Object::Dictionary(spaces) = resolve(self.document, Some(&entry))? else {
            return Ok(());
        };
        let Some(entry) = spaces.get(name).cloned() else {
            return Ok(());
        };
        // The dictionary's entry is usually a *reference* (`/Cs1 5 0 R`, `/R8 8 0 R`),
        // so it is resolved once here: the array checks below were reading a reference
        // and concluding "not an array", which is how a legal `[/Pattern]` space got
        // reported as unresolvable.
        let value = resolve(self.document, Some(&entry))?;
        let device_kind = match &value {
            Object::Name(name) => crate::shading::DeviceKind::of_name(name),
            _ => None,
        };
        let value = self.remap_colour_space(Some(resources.as_ref()), &value)?;
        // A `/Pattern` colour space may be an array `[/Pattern /DeviceRGB]` whose
        // second element is the underlying space an uncoloured pattern's colour is
        // given in (8.7.3.3); anything else here is a tint space `scn` converts.
        let underlying = match &value {
            Object::Array(items) => items.get(1).and_then(|item| {
                crate::shading::parse_space_with_fallback(self.document, item, self.cmyk_fallback())
                    .ok()
            }),
            _ => None,
        };
        if stroke {
            self.state.stroke_underlying = underlying;
        } else {
            self.state.underlying = underlying;
        }
        let is_pattern = matches!(&value, Object::Array(items)
            if items.first().and_then(Object::as_name) == Some(b"Pattern"));
        let parsed = if is_pattern {
            Some(Space::Pattern)
        } else {
            match crate::shading::parse_space_with_fallback(
                self.document,
                &value,
                self.cmyk_fallback(),
            ) {
                Ok(space) => Some(space),
                Err(_) => {
                    self.report
                        .note(format!("cs:{}", String::from_utf8_lossy(name)).as_bytes());
                    None
                }
            }
        };
        // `cs`/`CS` also set the current colour to the space's initial value
        // (8.6.8 Table 74), replacing whatever colour the previous space held.
        let colour = parsed
            .as_ref()
            .map(|space| crate::shading::initial_device_colour(device_kind, space));
        if stroke {
            self.state.stroke_space = parsed;
            if let Some(colour) = colour {
                self.state.stroke = colour;
            }
        } else {
            self.state.space = parsed;
            if let Some(colour) = colour {
                self.state.fill = colour;
            }
        }
        Ok(())
    }

    /// Code → glyph name from `/Encoding` (9.6.5): a named base encoding
    /// (`/WinAnsiEncoding` and friends), a dictionary's `/BaseEncoding`, and
    /// `/Differences` overriding it. A base encoding's code names the glyph
    /// through its character name, which is matched against `/CharProcs` keys.
    pub(super) fn type3_names(
        &mut self,
        font: &Dictionary,
        char_procs: &Dictionary,
    ) -> Option<Vec<Option<Vec<u8>>>> {
        let Ok(encoding) = resolve(self.document, font.get(b"Encoding")) else {
            return None;
        };
        let (base, differences) = match encoding {
            Object::Name(name) => (Some(name), None),
            Object::Dictionary(dict) => {
                let base = match dict.get(b"BaseEncoding") {
                    Some(base) => match resolve(self.document, Some(base)) {
                        Ok(Object::Name(name)) => Some(name),
                        _ => None,
                    },
                    None => None,
                };
                let differences = match dict.get(b"Differences") {
                    Some(differences) => match resolve(self.document, Some(differences)) {
                        Ok(Object::Array(items)) => Some(items),
                        _ => None,
                    },
                    None => None,
                };
                (base, differences)
            }
            _ => return None,
        };
        let mut names = vec![None; 256];
        let mut matched = false;
        if let Some(base) = base {
            let base = Encoding::from_name(&base);
            let mut by_character: BTreeMap<char, Vec<u8>> = BTreeMap::new();
            for (name, _) in char_procs.iter() {
                if let Some(character) = pdf2::encoding::glyph_name_character(name) {
                    by_character
                        .entry(character)
                        .or_insert_with(|| name.to_vec());
                }
            }
            for code in 0..=255_u16 {
                #[allow(clippy::cast_possible_truncation)]
                let code = code as u8;
                if let Some(character) = base.character(code)
                    && let Some(name) = by_character.get(&character)
                {
                    names[usize::from(code)] = Some(name.clone());
                    matched = true;
                }
            }
        }
        if let Some(differences) = differences {
            matched = true;
            let mut code: Option<usize> = None;
            for entry in &differences {
                match entry {
                    Object::Integer(value) => {
                        code = usize::try_from(*value).ok().filter(|value| *value < 256);
                    }
                    Object::Name(name) => {
                        if let Some(slot) = code.and_then(|at| names.get_mut(at)) {
                            *slot = Some(name.clone());
                        }
                        code = code.and_then(|at| at.checked_add(1)).filter(|at| *at < 256);
                    }
                    _ => {}
                }
            }
        }
        matched.then_some(names)
    }
}
