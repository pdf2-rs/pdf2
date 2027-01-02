//! Root re-exports of page-module public types.

pub use crate::page::{Page, PageBoxes, Rect};
pub use crate::page_annotation_fields::AnnotationDetail;
pub use crate::page_cid_fonts::{
    CidDefaultVerticalMetrics, CidFontDetail, CidSystemInfo, CidToGidMap, CidVerticalEntry,
    CidVerticalMetrics, CidWidthEntry,
};
pub use crate::page_color_space_resources::{
    CalGrayColorSpace, CalRgbColorSpace, DeviceNAttributes, DeviceNColorSpace, IccBasedColorSpace,
    IndexedColorSpace, LabColorSpace, PageColorSpaceDetails, PageColorSpaceResource,
    PatternColorSpace, SeparationColorSpace,
};
pub use crate::page_default_colorspaces::{PageDefaultColorSpaceEntry, PageDefaultColorSpaces};
pub use crate::page_extgstate::{
    ExtGStateBlackPointEntries, ExtGStateBlackPointState, ExtGStatePrintEntries,
    ExtGStatePrintState, PageExtGStateBlackPointState, PageExtGStatePrintState,
};
pub use crate::page_extgstate_alpha::{
    ExtGStateAlphaEntries, ExtGStateAlphaState, PageExtGStateAlphaState,
};
pub use crate::page_extgstate_blend::{
    ExtGStateBlendEntries, ExtGStateBlendState, PageExtGStateBlendState,
};
pub use crate::page_extgstate_color_functions::{
    ExtGStateColorFunction, ExtGStateColorFunctionEntries, ExtGStateColorFunctionState,
    PageExtGStateColorFunctionState,
};
pub use crate::page_extgstate_flatness::{
    ExtGStateFlatnessEntries, ExtGStateFlatnessState, PageExtGStateFlatnessState,
};
pub use crate::page_extgstate_font::{
    ExtGStateFontEntries, ExtGStateFontState, PageExtGStateFontState,
};
pub use crate::page_extgstate_halftone_origin::{
    ExtGStateHalftoneOriginEntries, ExtGStateHalftoneOriginState, PageExtGStateHalftoneOriginState,
};
pub use crate::page_extgstate_line::{
    ExtGStateLineEntries, ExtGStateLineState, PageExtGStateLineState,
};
pub use crate::page_extgstate_soft_mask::{
    ExtGStateSoftMask, ExtGStateSoftMaskDictionary, ExtGStateSoftMaskEntries,
    ExtGStateSoftMaskKind, ExtGStateSoftMaskSetting, ExtGStateSoftMaskSpec, ExtGStateSoftMaskState,
    ExtGStateSoftMaskTransfer, PageExtGStateSoftMaskState,
};
pub use crate::page_extgstate_stroke_adjust::{
    ExtGStateStrokeAdjustEntries, ExtGStateStrokeAdjustState, PageExtGStateStrokeAdjustState,
};
pub use crate::page_extgstate_tk::{
    ExtGStateTextKnockoutEntries, ExtGStateTextKnockoutState, PageExtGStateTextKnockoutState,
};
pub use crate::page_font_descriptor::{
    FontDescriptorDetail, FontDescriptorFlags, FontDescriptorStyle,
};
pub use crate::page_font_encodings::{
    FontCMapDetail, FontCMapSystemInfo, FontEncodingDetail, FontEncodingDifference, FontUseCMap,
};
pub use crate::page_form_xobject_ref::FormXObjectReference;
pub use crate::page_function_detail::{FunctionDetail, ShadingFunctionDetail};
pub use crate::page_group::PageGroup;
pub use crate::page_image_alternates::{
    ImageAlternate, ImageAlternateEntry, MAX_IMAGE_ALTERNATE_OC_ENTRIES, MAX_IMAGE_ALTERNATES,
};
pub use crate::page_image_intent::ImageIntentDetail;
pub use crate::page_image_object::{ImageObjectDetail, ImageObjectEntries, ImageObjectMask};
pub use crate::page_inventory::{FontDescendant, ImageData, PageFont, PageImage, PageInventory};
pub use crate::page_opi::{OpiDetail, OpiImageDetail, OpiProxyDetail, OpiResourceDetail};
pub use crate::page_pattern::PatternResourceDetail;
pub use crate::page_prepress::{BoxColorInfo, BoxStyle, SeparationInfo};
pub use crate::page_shading_resources::{
    PageShadingResourceDetail, ShadingFunction, ShadingResourceDetail, ShadingResourceEntries,
};
pub use crate::page_thumbnail::{MAX_THUMBNAIL_DIMENSION, PageThumbnail};
pub use crate::page_type3_fonts::{Type3CharProc, Type3FontDetail, Type3FontResources};
pub use crate::page_viewport::Viewport;
pub use crate::page_xobject_details::{
    FormXObjectDetail, FormXObjectResources, PostScriptXObjectDetail, XObjectDetail,
};
pub use crate::page_xobject_oc::{
    MAX_XOBJECT_OC_DEPTH, MAX_XOBJECT_OC_ENTRIES, PageXObjectOptionalContent,
    XObjectOptionalContent,
};
