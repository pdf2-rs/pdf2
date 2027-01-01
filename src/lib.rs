//! A PDF 2.0 (ISO 32000-2) reader and writer.
//!
//! Base objects live in [`object`], the tokenizer in [`lexer`], and the parser
//! in [`parser`]. Once the cross-reference reader lands, documents are opened
//! through `Document::open`.
#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod action;
mod action_3d_view;
mod action_detail;
mod action_detail_write;
mod action_embedded;
mod action_extended;
mod action_extended_write;
mod action_form;
mod action_launch;
mod action_launch_mac;
mod action_launch_unix;
mod action_launch_win;
mod action_movie;
mod action_next;
mod action_read;
mod action_rendition;
mod action_sound;
mod action_submit_form;
mod action_thread;
mod action_transition;
mod action_uri;
mod action_write;
pub mod additional_actions;
mod aes_fast;
mod annotation_alpha;
pub mod annotation_appearance;
mod annotation_cap;
pub mod annotation_caret;
pub mod annotation_exdata;
pub mod annotation_free_text;
pub mod annotation_geometry;
pub mod annotation_intent;
mod annotation_language;
pub mod annotation_line;
pub mod annotation_line_ends;
pub mod annotation_mk;
pub mod annotation_mk_extra;
pub mod annotation_movie;
pub mod annotation_oc;
pub mod annotation_page_reference;
pub mod annotation_path;
pub mod annotation_popup;
pub mod annotation_popup_open;
pub mod annotation_printer_mark;
pub mod annotation_redact;
pub mod annotation_redact_replacement;
pub mod annotation_reply;
pub mod annotation_review;
pub mod annotation_rich_text;
pub mod annotation_rotation;
pub mod annotation_screen;
pub mod annotation_sound;
pub mod annotation_stamp;
pub mod annotation_struct_parent;
pub mod annotation_style;
pub mod annotation_text_state;
pub mod annotation_trapnet;
pub mod annotation_watermark;
pub mod article_threads;
mod associated_files;
pub mod attachment_params;
mod caps;
pub mod catalog_permissions;
mod cmap;
mod cmap_encoding;
pub mod collection;
pub mod collection_colors;
mod collection_items;
pub mod collection_split;
mod collection_write;
pub mod content;
mod crypt_filter;
pub mod crypto;
pub mod date;
mod destination_detail;
mod destination_detail_sources;
mod destinations;
pub mod document;
mod document_decode_parms;
mod document_edit;
mod document_fax;
mod document_part_count;
mod document_part_leaf_count;
pub mod edit;
pub mod encoding;
mod encoding_tables;
pub mod error;
pub mod extensions;
mod extgstate_ais;
pub mod fax;
mod fax_params;
pub mod file_attachment;
mod file_counts;
pub mod file_spec_details;
pub mod filter;
pub mod form_authoring;
mod form_choice_options;
pub mod form_create;
mod form_data;
mod form_data_fdf;
mod form_default_resources;
mod form_field_count;
mod form_field_lock;
mod form_field_names;
mod form_metadata;
pub mod form_seed_value;
pub mod forms;
mod forms_lookup;
pub mod geospatial;
mod image_page;
mod indirect;
pub mod info;
pub mod inline_scan;
pub mod intents;
mod intents_ref;
mod intents_ref_write;
mod label_format;
pub mod labels;
pub mod lexer;
mod link_original_uri;
pub mod mark_info;
mod md5;
pub mod measure;
pub mod measure_rectilinear;
pub mod metadata;
mod metadata_attr;
mod metadata_preserve;
mod metadata_text;
mod movie_activation;
mod movie_activation_codec;
mod named_alternate_presentations;
mod named_appearance_streams;
mod named_destination_names;
mod named_destination_write;
mod named_pages;
mod named_renditions;
mod named_templates;
pub mod navigate;
mod needs_rendering;
pub mod object;
mod oc_config;
mod oc_config_intent;
mod oc_config_layout;
mod oc_config_layout_rules;
mod oc_membership;
mod oc_usage;
mod oc_usage_application;
mod oc_visibility;
pub mod optional_content;
mod optional_content_visibility;
pub mod page_color_space_resources;
pub mod page_default_colorspaces;
pub mod page_extgstate;
pub mod page_extgstate_alpha;
pub mod page_extgstate_blend;
pub mod page_extgstate_color_functions;
pub mod page_extgstate_flatness;
pub mod page_extgstate_font;
mod page_extgstate_halftone_origin;
pub mod page_extgstate_line;
pub mod page_extgstate_soft_mask;
pub mod page_extgstate_stroke_adjust;
pub mod page_extgstate_tk;
pub mod page_form_xobject_ref;
pub mod page_group;
pub mod page_image_intent;
pub mod page_inventory;
pub mod page_metadata;
pub mod page_output_intents;
pub mod page_pattern;
pub mod page_prepress;
pub mod page_pressteps;
mod page_shading_function;
mod page_shading_read;
pub mod page_shading_resources;
pub mod page_struct_parents;
pub mod page_thumbnail;
pub mod page_viewport;
pub mod page_xobject_details;
pub mod point_data;
mod rendition_detail;
mod selector_rendition;
mod slideshow_detail;
mod sound_object;
pub mod viewer_print;
pub mod xmp_xml;

mod outline_action;
mod outline_author;
mod outline_colour;
mod outline_count;
mod outline_depth;
mod outline_entry;
mod outline_titles;
pub mod page;
mod page_annotation_fields;
mod page_annotation_flags;
mod page_boxes;
mod page_content_bytes;
mod page_content_cache;
mod page_count;
mod page_dpart;
mod page_geospatial_presence;
mod page_identity;
mod page_import;
mod page_label_presence;
mod page_link_counts;
mod page_measurement_presence;
mod page_piece_count;
mod page_piece_presence;
mod page_props;
mod page_template_instantiated;
mod page_transition_fields;
mod stream_data;
pub mod stream_external_file;
pub use page_pressteps::{
    PRESSTEPS_MAX_NODES, PresentationStep, PresentationStepEntry, PresentationSteps,
};
pub use page_props::PageTransition;
mod unicode_font;
pub use unicode_font::TextLine;

/// Width of `text` in points at `font_size` using the Unicode authoring glyph
/// advances.
///
/// This measures the bundled fallback glyphs used by [`DocumentBuilder::add_text_page`]
/// for lines outside WinAnsi and is useful for laying out wrapping in callers;
/// WinAnsi-only lines are drawn with the built-in Helvetica face.
#[must_use]
pub fn unicode_text_width(text: &str, font_size: f64) -> f64 {
    unicode_font::text_width(text, font_size)
}
pub mod parser;
mod part_author;
pub mod parts;
pub mod piece;
pub mod requirements;
mod requirements_presence;
pub mod structure;
pub mod transparency;
pub mod viewer;
pub mod viewer_boundary;
mod write_encryption;
mod write_encryption_save;
pub mod writer;
mod writer_support;
mod xref_stream;
mod xref_table;

pub use action_3d_view::{GoTo3DView, GoTo3DViewTarget};
pub use action_detail::{
    ACTION_AGGREGATE_MAX_ENTRIES, ActionDetail, LinkActionDetail, OcgStateChange,
    RESET_FORM_FLAG_MASK, RESET_FORM_INCLUDE_EXCLUDE, SUBMIT_FORM_CANONICAL_FORMAT,
    SUBMIT_FORM_EMBED_FORM, SUBMIT_FORM_EXCLUDE_F_KEY, SUBMIT_FORM_EXCLUDE_NON_USER_ANNOTATIONS,
    SUBMIT_FORM_EXPORT_FORMAT, SUBMIT_FORM_FLAG_MASK, SUBMIT_FORM_GET_METHOD,
    SUBMIT_FORM_INCLUDE_ANNOTATIONS, SUBMIT_FORM_INCLUDE_APPEND_SAVES, SUBMIT_FORM_INCLUDE_EXCLUDE,
    SUBMIT_FORM_INCLUDE_NO_VALUE_FIELDS, SUBMIT_FORM_SUBMIT_COORDINATES, SUBMIT_FORM_SUBMIT_PDF,
    SUBMIT_FORM_XFDF,
};
pub use action_embedded::{
    GOTO_E_TARGET_MAX_DEPTH, GoToDpAction, GoToDpTarget, GoToEAction, GoToETarget,
    GoToETargetAnnotation, GoToETargetPage, GoToETargetRelation,
};
pub use action_extended::{ExtendedAction, ExtendedActionStep, LinkExtendedActionDetail};
pub use action_launch::LaunchActionDetail;
pub use action_launch_mac::LaunchMacDetail;
pub use action_launch_unix::LaunchUnixDetail;
pub use action_launch_win::{LaunchWinDetail, LaunchWinOperation};
pub use action_movie::{MOVIE_OPERATIONS, MovieAction};
pub use action_next::{ACTION_NEXT_MAX_DEPTH, ACTION_NEXT_MAX_ENTRIES, ActionStep, LinkActionStep};
pub use action_rendition::{RENDITION_OPERATION_MAX, RenditionAction};
pub use action_sound::SoundAction;
pub use action_submit_form::{MAX_SUBMIT_FORM_CHARSET_BYTES, SubmitFormAction};
pub use action_thread::{ThreadActionDetail, ThreadBeadSelector, ThreadDestination};
pub use action_transition::{TRANSITION_DIRECTIONS, TransitionAction};
pub use action_uri::UriActionDetail;
pub use additional_actions::{
    AnnotationAdditionalActions, AnnotationPageEventActions, CatalogAdditionalActions,
    PageAdditionalActions,
};
pub use annotation_alpha::AnnotationAlphaDetail;
pub use annotation_appearance::{AnnotationAppearance, AppearanceRole};
pub use annotation_caret::{CARET_SYMBOLS, CaretAnnotation};
pub use annotation_exdata::{AnnotationExData, AnnotationExDataValue, MAX_EXDATA_ENTRIES};
pub use annotation_free_text::{FreeTextAnnotation, FreeTextProperties};
pub use annotation_geometry::AnnotationGeometry;
pub use annotation_intent::{
    FREE_TEXT_ANNOTATION_INTENTS, LINE_ANNOTATION_INTENTS, POLYGON_ANNOTATION_INTENTS,
};
pub use annotation_line::{LINE_CAPTION_POSITIONS, LineAnnotation, LineAnnotationProperties};
pub use annotation_line_ends::{LINE_ENDINGS, LineEndings};
pub use annotation_mk::AnnotationAppearanceCharacteristics;
pub use annotation_mk_extra::{AnnotationIconFit, WidgetAppearanceEntries};
pub use annotation_movie::{
    MovieAnnotation, MovieAnnotationActivation, MovieDictionary, MoviePoster,
};
pub use annotation_page_reference::AnnotationPageReference;
pub use annotation_path::{AnnotationPathAnnotation, AnnotationPathSegment, MAX_PATH_SEGMENTS};
pub use annotation_popup::AnnotationPopup;
pub use annotation_printer_mark::PrinterMarkAnnotation;
pub use annotation_redact::{RedactAnnotation, RedactProperties};
pub use annotation_redact_replacement::RedactReplacement;
pub use annotation_reply::{AnnotationReply, ReplyKind};
pub use annotation_review::{
    ANNOTATION_STATE_MODELS, AnnotationReviewState, HIGHLIGHT_MODES, MARKED_STATES, REVIEW_STATES,
};
pub use annotation_rich_text::{AnnotationRichText, MAX_RICH_TEXT_BYTES};
pub use annotation_screen::ScreenAnnotation;
pub use annotation_sound::{SOUND_ANNOTATION_ICONS, SoundAnnotation};
pub use annotation_stamp::{STAMP_INTENTS, StampAnnotation};
pub use annotation_style::{
    AnnotationBorderEffect, AnnotationBorderStyle, BLEND_MODES, BORDER_EFFECT_STYLES, BORDER_STYLES,
};
pub use annotation_text_state::{TEXT_ANNOTATION_ICONS, TextAnnotationState};
pub use annotation_trapnet::{TrapNetAnnotation, TrapNetProperties};
pub use annotation_watermark::{WatermarkAnnotation, WatermarkProperties};
pub use article_threads::{ArticleBead, ArticleBeadEntry, ArticleThread, ArticleThreadEntry};
pub use attachment_params::{AttachmentIntegrity, AttachmentParameters};
pub use catalog_permissions::CatalogPermissions;
pub use cmap::{Predefined as PredefinedCMap, render::Codes as PredefinedCMapCodes};
pub use cmap_encoding::{DecodedCodes, EncodingCMap};
pub use collection::{Collection, CollectionField, CollectionSort};
pub use collection_colors::CollectionColors;
pub use collection_items::{CollectionItemValue, CollectionItemValues};
pub use collection_split::CollectionSplit;
pub use content::{PageHits, PageMatches, SearchHit, SearchMatch, TextSpan};
pub use crypto::{Encryption, EncryptionInfo};
pub use date::PdfDate;
pub use destination_detail::{
    DestinationDetail, DestinationViewDetail, OutlineDestinationDetail, RemoteDestinationDetail,
};
pub use document::{
    DEFAULT_OBJECT_LIMIT, DEFAULT_PAGE_LIMIT, Document, DocumentId, Linearization, XrefEntry,
};
pub use edit::MutableDocument;
pub use encoding::Encoding;
pub use error::{Error, Result};
pub use extensions::DeveloperExtension;
pub use extgstate_ais::{
    ExtGStateAlphaIsShapeEntries, ExtGStateAlphaIsShapeState, PageExtGStateAlphaIsShapeState,
};
pub use file_attachment::FileAttachmentAnnotation;
pub use file_spec_details::{FileSpecDetails, RelatedFileSpec};
pub use filter::{Filter, FilterSpec, Predictor};
pub use form_authoring::{FieldAdditionalActions, FormFieldAppearances, WidgetAppearance};
pub use form_create::{
    CheckboxFieldSpec, ChoiceFieldSpec, PushButtonSpec, RadioGroupSpec, RadioOption,
    SignatureFieldSpec, TextFieldSpec,
};
pub use form_data::{FormData, FormDataField};
pub use form_default_resources::{FormDefaultResources, FormFontResource};
pub use form_field_lock::{FIELD_LOCK_ACTIONS, FormFieldLock};
pub use form_metadata::FormFieldMetadata;
pub use form_seed_value::{FieldSeedValue, SeedValueCertificate, SeedValueTimestamp};
pub use forms::{ChoiceOption, Field, FieldKind, FieldValue, Widget, field, fields};
pub use geospatial::{CoordinateSystem, Geospatial};
pub use image_page::{ImageFormat, ImagePage, MAX_IMAGE_DIMENSION};
pub use info::{DocumentInfo, InfoExtras, InfoTrapped};
pub use intents::{OutputIntent, OutputIntentEntry};
pub use intents_ref::OutputIntentProfileRef;
pub use intents_ref_write::OutputIntentProfileRefEntry;
pub use labels::PageLabelRange;
pub use lexer::{Lexer, Token};
pub use mark_info::MarkInfo;
pub use measure::Measurement;
pub use measure_rectilinear::{NumberFormat, RectilinearMeasure};
pub use metadata::{MetadataExtras, MetadataFields, XmpMetadata};
pub use movie_activation::{
    MOVIE_ACTIVATION_MAX_ENTRIES, MOVIE_MODES, MovieActivation, MovieMode, MovieScale, MovieTime,
    MovieWindowPosition,
};
pub use named_alternate_presentations::{
    NamedAlternatePresentation, NamedAlternatePresentationEntry,
};
pub use named_appearance_streams::NamedAppearanceStream;
pub use named_destination_write::NamedDestinationEntry;
pub use named_pages::{NamedPage, NamedPageEntry, NamedPageTarget};
pub use named_renditions::NamedRendition;
pub use named_templates::{NamedTemplate, NamedTemplateEntry};
pub use navigate::{
    Action, Annotation, AssociatedFile, Destination, DestinationKind, EmbeddedFile, Link,
    LinkAction, LinkDetail, NamedDestination, OutlineItem, RemoteDestination,
};
pub use object::{Dictionary, Object, ObjectId, PdfString, Stream, StringFormat};
pub use oc_config::{OptionalContentConfiguration, OptionalContentGroupSpec};
pub use oc_config_intent::OptionalContentConfigurationIntent;
pub use oc_config_layout::{OcOrderEntry, OptionalContentLayout, OptionalContentListMode};
pub use oc_membership::{
    MAX_OC_MEMBERSHIP_ENTRIES, OptionalContentMembership, OptionalContentMembershipPolicy,
};
pub use oc_usage::{
    OptionalContentCreatorInfo, OptionalContentUsage, OptionalContentUsageState,
    OptionalContentUsageUser, OptionalContentUsageUserType, OptionalContentUsageZoom,
};
pub use oc_usage_application::OptionalContentUsageApplication;
pub use oc_visibility::{
    MAX_OC_VISIBILITY_DEPTH, MAX_OC_VISIBILITY_ENTRIES, OptionalContentVisibilityExpression,
};
pub use optional_content::{
    OptionalContent, OptionalContentBaseState, OptionalContentDefault, OptionalContentGroup,
};
pub use outline_action::{OutlineActionNode, OutlineActionStepNode};
pub use outline_author::{ActionOutlineEntry, DestinationView, OutlineDestination, OutlineEntry};
pub use outline_colour::StyledOutlineItem;
pub use outline_entry::{ActionStepOutlineEntry, StyledOutlineEntry};
pub use part_author::DocumentPartEntry;
pub use rendition_detail::{RenditionDetail, RenditionKind};
pub use selector_rendition::SelectorRendition;
pub use slideshow_detail::{SlideshowDetail, SlideshowResource};
pub use sound_object::{SOUND_ENCODINGS, SOUND_OBJECT_MAX_ENTRIES, SoundEncoding, SoundObject};
pub use stream_external_file::{EXTERNAL_STREAM_FILE_MAX_ENTRIES, ExternalStreamFile};
mod page_label_write;
pub use page::{Page, PageBoxes, Rect};
pub use page_annotation_fields::AnnotationDetail;
pub use page_color_space_resources::{
    CalGrayColorSpace, CalRgbColorSpace, DeviceNAttributes, DeviceNColorSpace, IccBasedColorSpace,
    IndexedColorSpace, LabColorSpace, PageColorSpaceDetails, PageColorSpaceResource,
    PatternColorSpace, SeparationColorSpace,
};
pub use page_default_colorspaces::{PageDefaultColorSpaceEntry, PageDefaultColorSpaces};
pub use page_extgstate::{
    ExtGStateBlackPointEntries, ExtGStateBlackPointState, ExtGStatePrintEntries,
    ExtGStatePrintState, PageExtGStateBlackPointState, PageExtGStatePrintState,
};
pub use page_extgstate_alpha::{
    ExtGStateAlphaEntries, ExtGStateAlphaState, PageExtGStateAlphaState,
};
pub use page_extgstate_blend::{
    ExtGStateBlendEntries, ExtGStateBlendState, PageExtGStateBlendState,
};
pub use page_extgstate_color_functions::{
    ExtGStateColorFunction, ExtGStateColorFunctionEntries, ExtGStateColorFunctionState,
    PageExtGStateColorFunctionState,
};
pub use page_extgstate_flatness::{
    ExtGStateFlatnessEntries, ExtGStateFlatnessState, PageExtGStateFlatnessState,
};
pub use page_extgstate_font::{ExtGStateFontEntries, ExtGStateFontState, PageExtGStateFontState};
pub use page_extgstate_halftone_origin::{
    ExtGStateHalftoneOriginEntries, ExtGStateHalftoneOriginState, PageExtGStateHalftoneOriginState,
};
pub use page_extgstate_line::{ExtGStateLineEntries, ExtGStateLineState, PageExtGStateLineState};
pub use page_extgstate_soft_mask::{
    ExtGStateSoftMask, ExtGStateSoftMaskDictionary, ExtGStateSoftMaskEntries,
    ExtGStateSoftMaskKind, ExtGStateSoftMaskSetting, ExtGStateSoftMaskSpec, ExtGStateSoftMaskState,
    ExtGStateSoftMaskTransfer, PageExtGStateSoftMaskState,
};
pub use page_extgstate_stroke_adjust::{
    ExtGStateStrokeAdjustEntries, ExtGStateStrokeAdjustState, PageExtGStateStrokeAdjustState,
};
pub use page_extgstate_tk::{
    ExtGStateTextKnockoutEntries, ExtGStateTextKnockoutState, PageExtGStateTextKnockoutState,
};
pub use page_form_xobject_ref::FormXObjectReference;
pub use page_group::PageGroup;
pub use page_image_intent::ImageIntentDetail;
pub use page_inventory::{FontDescendant, ImageData, PageFont, PageImage, PageInventory};
pub use page_pattern::PatternResourceDetail;
pub use page_prepress::{BoxColorInfo, BoxStyle, SeparationInfo};
pub use page_shading_resources::{
    PageShadingResourceDetail, ShadingFunction, ShadingResourceDetail, ShadingResourceEntries,
};
pub use page_thumbnail::{MAX_THUMBNAIL_DIMENSION, PageThumbnail};
pub use page_viewport::Viewport;
pub use page_xobject_details::{
    FormXObjectDetail, FormXObjectResources, PostScriptXObjectDetail, XObjectDetail,
};
pub use parser::stream::ContentToken;
pub use parser::{IndirectObject, Parser, parse_indirect_object, parse_object};
pub use parts::DocumentPart;
pub use piece::PagePiece;
pub use point_data::{MAX_POINT_DATA_POINTS, PointData};
pub use requirements::DocumentRequirement;
pub use structure::{StructChild, StructNode};
pub use viewer::ViewerPreferences;
pub use viewer_boundary::{PAGE_BOUNDARY_NAMES, ViewerBoundaryPreferences};
pub use viewer_print::ViewerPrintPreferences;
pub use writer::DocumentBuilder;
