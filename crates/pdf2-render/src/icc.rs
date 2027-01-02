//! `/ICCBased` colour management (`8.6.5.5`, `8.6.5.8`), behind the `icc`
//! feature.
//!
//! A profile is a stream whose bytes `moxcms` parses; the transform to sRGB is
//! expensive to build (its own tests note a 256 KiB thread stack for one), and
//! profiles repeat across a page, so one transform per
//! (profile, intent) is built once and shared through the [`TransformCache`] —
//! the same shape as the glyph cache in `font.rs`.
//!
//! What a profile cannot do is refused by name rather than approximated: an
//! `/N` that disagrees with the profile's own component count, a device-link
//! profile with no transform to sRGB, and an `/ICCBased` image carrying an
//! `/Alternates` a managed reader would have to choose between.
//!
//! `moxcms` needs `std` (`std::io` in its reader), so the `icc` feature is
//! incompatible with `no_std` — it is off by default, and the `no_std` build
//! never sees it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::rc::Rc;

use moxcms::ColorProfile;
use moxcms::RenderingIntent;
use moxcms::TransformExecutor;

use crate::canvas::Color;
use crate::{Error, Result};

/// The colour spaces an `/ICCBased` profile's samples are in, and the layout
/// each transform reads them as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Space {
    Gray,
    Rgb,
    Cmyk,
}

impl Space {
    /// The layout `moxcms` reads this space's samples in.
    fn layout(self) -> moxcms::Layout {
        match self {
            Self::Gray => moxcms::Layout::Gray,
            Self::Rgb => moxcms::Layout::Rgb,
            Self::Cmyk => moxcms::Layout::Rgba,
        }
    }
}

type TransformKey = (*const ColorProfile, Space, i64);
type SharedTransform = Rc<dyn TransformExecutor<f64>>;
type TransformCache = BTreeMap<TransformKey, SharedTransform>;

/// An `/ICCBased` space: the parsed profile, the layout its samples are in, and
/// the rendering intent `8.6.5.8` names.
///
/// `moxcms` owns the profile bytes, so the cache keys the transform on the
/// profile's address — two arrays referencing the same profile stream share one
/// transform.
#[derive(Clone)]
pub(crate) struct Icc {
    profile: Rc<ColorProfile>,
    space: Space,
    intent: i64,
    /// The transform for this (profile, space, intent), built on first colour
    /// and reused after: a transform is expensive to build and pages repeat.
    cache: RefCell<TransformCache>,
}

impl std::fmt::Debug for Icc {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Icc")
            .field("space", &self.space)
            .field("intent", &self.intent)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Icc {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.profile, &other.profile)
            && self.space == other.space
            && self.intent == other.intent
    }
}

impl Icc {
    /// The number of components the profile's own header states.
    pub(crate) fn components(&self) -> usize {
        match self.space {
            Space::Gray => 1,
            Space::Rgb => 3,
            Space::Cmyk => 4,
        }
    }

    /// A colour from `values` (0–1 each), through the transform for this
    /// profile's space and the `/Intent` it was parsed with (`8.6.5.8`), built
    /// once and cached — the glyph cache's shape applied to colour.
    pub(crate) fn color(&self, values: &[f64]) -> Color {
        self.color_with_intent(values, None)
    }

    /// A colour from `values` (0–1 each) through the transform for `intent`
    /// (`8.6.5.8`): the graphics state's current rendering intent when the
    /// caller states one, and the `/Intent` the profile was parsed with
    /// otherwise. The cache is keyed by intent, so a page that changes `ri`
    /// builds one transform per intent it uses and reuses each.
    pub(crate) fn color_with_intent(&self, values: &[f64], intent: Option<i64>) -> Color {
        let intent = intent.unwrap_or(self.intent);
        let executor =
            match self
                .cache
                .borrow_mut()
                .entry((Rc::as_ptr(&self.profile), self.space, intent))
            {
                Entry::Occupied(entry) => Rc::clone(entry.get()),
                Entry::Vacant(entry) => match build(&self.profile, self.space, intent) {
                    Ok(executor) => {
                        entry.insert(Rc::clone(&executor));
                        executor
                    }
                    // A profile the transform cannot be built from paints black
                    // rather than guessing: the refusal is by name at parse time.
                    Err(_) => return Color::BLACK,
                },
            };
        let count = self.components();
        let mut src = Vec::with_capacity(count);
        for value in values.iter().take(count) {
            src.push(value.clamp(0.0, 1.0));
        }
        src.resize(count, 0.0);
        let mut dst = [0.0_f64; 3];
        if executor.transform(&src, &mut dst).is_err() {
            return Color::BLACK;
        }
        Color::rgb(
            dst[0].clamp(0.0, 1.0),
            dst[1].clamp(0.0, 1.0),
            dst[2].clamp(0.0, 1.0),
        )
    }
}

/// Build the sRGB transform for one (profile, space, intent).
fn build(
    profile: &ColorProfile,
    space: Space,
    intent: i64,
) -> Result<Rc<dyn TransformExecutor<f64>>> {
    // A device-link profile has no device-side colour the transform can reach:
    // refused by name, not approximated.
    if profile.profile_class == moxcms::ProfileClass::DeviceLink {
        return Err(Error::Unsupported {
            what: "a device-link ICC profile with no transform to sRGB",
        });
    }
    let options = moxcms::TransformOptions {
        rendering_intent: RenderingIntent::try_from(u32::try_from(intent.max(0)).unwrap_or(0))
            .unwrap_or_default(),
        ..Default::default()
    };
    profile
        .create_transform_f64(
            space.layout(),
            &ColorProfile::new_srgb(),
            moxcms::Layout::Rgb,
            options,
        )
        .map(|executor| Rc::new(ExecutorWrapper(executor)) as Rc<dyn TransformExecutor<f64>>)
        .map_err(|_| Error::Unsupported {
            what: "an ICC profile with no transform to sRGB",
        })
}

/// Wrap a `moxcms` executor so the cache can hold it in an `Rc`.
struct ExecutorWrapper(std::sync::Arc<dyn TransformExecutor<f64>>);

impl TransformExecutor<f64> for ExecutorWrapper {
    fn transform(&self, src: &[f64], dst: &mut [f64]) -> std::result::Result<(), moxcms::CmsError> {
        self.0.transform(src, dst)
    }
}

/// Parse the profile stream of an `/ICCBased` array (`8.6.5.5`).
///
/// `/N` is the authority for the sample count; the profile's own header decides
/// the layout the transform reads, and a disagreement between the two is a
/// refusal by name, not a fallback. A stream that does not parse at all is
/// `None` — the caller falls back to the component-count mapping, which is what
/// an unmanaged reader does today.
pub(crate) fn parse(
    document: &pdf2::Document,
    items: &[pdf2::Object],
    intent: i64,
) -> Result<Option<Icc>> {
    let Some(pdf2::Object::Reference(id)) = items.get(1) else {
        return Ok(None);
    };
    parse_stream(document, *id, intent)
}

/// Parse one indirect profile stream, shared by `/ICCBased` and output intents.
fn parse_stream(document: &pdf2::Document, id: pdf2::ObjectId, intent: i64) -> Result<Option<Icc>> {
    // The profile is a *stream*: its bytes live in the stream, and a writer may
    // compress it — `stream_data` decodes the filters, which is what the ICC
    // bytes must be.
    let bytes = document.stream_data(id)?;
    let Some(profile) = parse_bytes(&bytes, intent) else {
        return Ok(None);
    };
    // `/N` states the sample count (`8.6.5.5`); when it disagrees with the
    // profile's own component count the page is refused by name.
    let declared = profile_dict_n(document, id);
    let stated = profile.components();
    if declared != 0 && declared != i64::try_from(stated).unwrap_or(0) {
        return Err(Error::Unsupported {
            what: "an /ICCBased space whose /N disagrees with its profile",
        });
    }
    Ok(Some(profile))
}

/// Parse ICC bytes that do not belong to a document object, such as the bundled
/// last-resort CMYK profile.
fn parse_bytes(bytes: &[u8], intent: i64) -> Option<Icc> {
    let profile = ColorProfile::new_from_slice(bytes).ok()?;
    let space = match profile.color_space {
        moxcms::DataColorSpace::Gray => Space::Gray,
        moxcms::DataColorSpace::Rgb => Space::Rgb,
        moxcms::DataColorSpace::Cmyk => Space::Cmyk,
        _ => return None,
    };
    Some(Icc {
        profile: Rc::new(profile),
        space,
        intent,
        cache: RefCell::new(BTreeMap::new()),
    })
}

/// The `/N` the profile stream's dictionary states, when it states one.
fn profile_dict_n(document: &pdf2::Document, id: pdf2::ObjectId) -> i64 {
    document
        .stream(id)
        .ok()
        .and_then(|stream| stream.dict().get(b"N").and_then(pdf2::Object::as_integer))
        .unwrap_or(0)
}

/// Catalog output-intent profiles, resolved once per device space and render.
///
/// PDF/A's `GTS_PDFA1` intent wins over other subtypes. A missing, malformed or
/// unusable profile is cached as `None`, leaving the unmanaged device space in
/// place rather than making an otherwise renderable page fail.
struct OutputIntentEntry {
    id: pdf2::ObjectId,
    profile: Rc<Icc>,
}

#[derive(Default)]
pub(crate) struct OutputIntentCache {
    entries: RefCell<BTreeMap<Space, Option<OutputIntentEntry>>>,
}

#[cfg(feature = "icc-default-cmyk")]
std::thread_local! {
    static BUNDLED_CMYK: std::cell::OnceCell<Option<Rc<Icc>>> = const {
        std::cell::OnceCell::new()
    };
}

/// The bundled perceptual CMYK profile, parsed once per thread without a
/// document object number and shared across renders. It is only a last-resort
/// display transform, not a SWOP replacement or a profile for conversion to CMYK.
#[cfg(feature = "icc-default-cmyk")]
pub(crate) fn bundled_cmyk() -> Option<Rc<Icc>> {
    BUNDLED_CMYK.with(|cache| {
        cache
            .get_or_init(|| {
                parse_bytes(include_bytes!("data/icc/CGATS001Compat-v2-micro.icc"), 0).map(Rc::new)
            })
            .clone()
    })
}

impl OutputIntentCache {
    pub(crate) fn resolve(&self, document: &pdf2::Document, space: Space) -> Option<Rc<Icc>> {
        if let Some(cached) = self.entries.borrow().get(&space) {
            return cached.as_ref().map(|entry| Rc::clone(&entry.profile));
        }
        let resolved = self.resolve_uncached(document, space);
        let profile = resolved.as_ref().map(|entry| Rc::clone(&entry.profile));
        self.entries.borrow_mut().insert(space, resolved);
        profile
    }

    /// The profile references for all three device spaces, resolved under a
    /// single borrow once they are cached.
    pub(crate) fn resolve_ids(&self, document: &pdf2::Document) -> [Option<pdf2::ObjectId>; 3] {
        let spaces = [Space::Gray, Space::Rgb, Space::Cmyk];
        let cached: [Option<Option<pdf2::ObjectId>>; 3] = {
            let entries = self.entries.borrow();
            spaces.map(|space| {
                entries
                    .get(&space)
                    .map(|entry| entry.as_ref().map(|entry| entry.id))
            })
        };
        let mut ids = [None; 3];
        for (index, space) in spaces.into_iter().enumerate() {
            ids[index] = match cached[index] {
                Some(id) => id,
                None => self.resolve_id(document, space),
            };
        }
        ids
    }

    /// The profile reference for object-level image and shading remapping.
    pub(crate) fn resolve_id(
        &self,
        document: &pdf2::Document,
        space: Space,
    ) -> Option<pdf2::ObjectId> {
        if let Some(cached) = self.entries.borrow().get(&space) {
            return cached.as_ref().map(|entry| entry.id);
        }
        let resolved = self.resolve_uncached(document, space);
        let id = resolved.as_ref().map(|entry| entry.id);
        self.entries.borrow_mut().insert(space, resolved);
        id
    }

    fn resolve_uncached(
        &self,
        document: &pdf2::Document,
        space: Space,
    ) -> Option<OutputIntentEntry> {
        let intents = document.output_intents().ok()?;
        // Two stable passes prefer PDF/A without allocating a reordered list.
        for pdfa in [true, false] {
            for intent in &intents {
                if (intent.subtype == "GTS_PDFA1") != pdfa {
                    continue;
                }
                let Some(id) = intent.destination_profile else {
                    continue;
                };
                let Ok(Some(profile)) = parse_stream(document, id, 0) else {
                    continue;
                };
                if profile.space == space {
                    return Some(OutputIntentEntry {
                        id,
                        profile: Rc::new(profile),
                    });
                }
            }
        }
        None
    }
}

#[cfg(all(test, feature = "icc-default-cmyk"))]
mod tests {
    #[test]
    fn bundled_profile_is_cached_across_calls() {
        let first = super::bundled_cmyk().expect("bundled profile parses");
        let second = super::bundled_cmyk().expect("cached profile remains available");
        assert!(std::rc::Rc::ptr_eq(&first, &second));
        assert_eq!(first.components(), 4);
    }
}
