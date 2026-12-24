//! Wave-21 PDF/A and PDF 2.0 clause modules: page-label number trees,
//! sibling form field names, choice-field options, stream filter entries and
//! annotation quadrant points, declared through one root module so `main.rs`
//! stays under the 500-line source gate.

use pdf2::Document;

use crate::validate::Finding;

#[path = "validate_choice_options.rs"]
pub(crate) mod validate_choice_options;
#[path = "validate_form_names.rs"]
pub(crate) mod validate_form_names;
#[path = "validate_page_labels.rs"]
pub(crate) mod validate_page_labels;
#[path = "validate_quadpoints.rs"]
pub(crate) mod validate_quadpoints;
#[path = "validate_stream_filters.rs"]
pub(crate) mod validate_stream_filters;

/// The wave-21 PDF 2.0 conformance rules shared by every PDF/A part: page
/// label trees, sibling field names, choice-field options, stream filter
/// entries and annotation quadrant points.
pub(crate) fn wave21_rules(document: &Document) -> Vec<Finding> {
    let mut findings = validate_page_labels::page_label_rules(document);
    findings.extend(validate_form_names::form_field_name_rules(document));
    findings.extend(validate_choice_options::choice_option_rules(document));
    findings.extend(validate_stream_filters::stream_filter_rules(document));
    findings.extend(validate_quadpoints::annotation_quadpoint_rules(document));
    findings
}
