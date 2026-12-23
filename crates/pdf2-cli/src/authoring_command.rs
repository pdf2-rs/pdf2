//! Parsed forms of the grouped authoring commands.

use std::path::PathBuf;

use crate::args::Run;

/// A parsed authoring command.
#[derive(Debug, Clone, PartialEq)]
pub enum AuthoringCommand {
    /// `set-choice`: select one or more choice field options.
    SetChoice {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Selected export or display values; empty clears the value.
        values: Vec<String>,
        /// Explicit `/NeedAppearances` preference: `None` auto, `Some(true)`
        /// asks the viewer, `Some(false)` requires a regenerated appearance.
        need_appearances: Option<bool>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `regenerate-form-appearances`: rebuild text and choice appearances.
    RegenerateFormAppearances {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-measurement`: write a page's rectilinear `/Measure`.
    SetMeasurement {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// JSON file describing the measurement.
        measure: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-measurement`: remove a page's `/Measure`.
    ClearMeasurement {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-geospatial`: write a page's geospatial `/Measure`.
    SetGeospatial {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// JSON file describing the geospatial measure.
        geospatial: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-geospatial`: remove a page's geospatial `/Measure`.
    ClearGeospatial {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-requirements`: replace the catalog `/Requirements` array.
    SetRequirements {
        /// Shared run options.
        run: Run,
        /// JSON file containing the requirements array.
        requirements: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-requirements`: remove the catalog `/Requirements` array.
    ClearRequirements {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-piece-info`: write one page `/PieceInfo` application entry.
    SetPieceInfo {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Application name key.
        application: String,
        /// File whose bytes become the `/Private` stream.
        data_file: PathBuf,
        /// Optional `/LastModified` PDF date string.
        last_modified: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-piece-info`: remove one application entry, or all page entries.
    ClearPieceInfo {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Application entry to remove; absent clears the page `/PieceInfo`.
        application: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-named-destinations`: replace catalog named destinations from JSON.
    SetNamedDestinations {
        /// Shared run options.
        run: Run,
        /// JSON file containing the named destination array.
        destinations: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-named-destinations`: remove catalog named destinations.
    ClearNamedDestinations {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-viewer-preferences`: write catalog `/ViewerPreferences` from JSON.
    SetViewerPreferences {
        /// Shared run options.
        run: Run,
        /// JSON file with viewer preference flags and name modes.
        preferences: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-viewer-preferences`: remove catalog `/ViewerPreferences`.
    ClearViewerPreferences {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-page-labels`: remove the catalog `/PageLabels` number tree.
    ClearPageLabels {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-page-mode`: set or clear the catalog `/PageMode`.
    SetPageMode {
        /// Shared run options.
        run: Run,
        /// `/PageMode` name, or `None` to remove the entry.
        mode: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-page-layout`: set or clear the catalog `/PageLayout`.
    SetPageLayout {
        /// Shared run options.
        run: Run,
        /// `/PageLayout` name, or `None` to remove the entry.
        layout: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-language`: set the catalog `/Lang` tag.
    SetLanguage {
        /// Shared run options.
        run: Run,
        /// BCP 47 language tag.
        language: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-language`: remove the catalog `/Lang` tag.
    ClearLanguage {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-marked`: set or clear the catalog `/MarkInfo /Marked` flag.
    SetMarked {
        /// Shared run options.
        run: Run,
        /// Whether `/Marked true` is written.
        marked: bool,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-open-action`: point `/OpenAction` at a page or URI.
    SetOpenAction {
        /// Shared run options.
        run: Run,
        /// URI action target, if given.
        uri: Option<String>,
        /// One-based page target with a `/Fit` view, if given.
        page: Option<usize>,
        /// Existing named destination target, if given.
        destination: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-open-action`: remove the catalog `/OpenAction`.
    ClearOpenAction {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-extensions`: replace catalog `/Extensions` from JSON.
    SetExtensions {
        /// Shared run options.
        run: Run,
        /// JSON file containing the developer extension array.
        extensions: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-extensions`: remove catalog `/Extensions`.
    ClearExtensions {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-output-intents`: replace catalog `/OutputIntents` from JSON.
    SetOutputIntents {
        /// Shared run options.
        run: Run,
        /// JSON file containing the output intent array.
        intents: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-output-intents`: remove catalog `/OutputIntents`.
    ClearOutputIntents {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-transition`: set a page `/Trans` transition.
    SetTransition {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Transition style name.
        style: String,
        /// Optional `/D` duration in seconds.
        duration: Option<f64>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-transition`: remove a page `/Trans` dictionary.
    ClearTransition {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-duration`: set a page `/Dur` duration in seconds.
    SetDuration {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// `/Dur` seconds.
        seconds: f64,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-duration`: remove a page `/Dur`.
    ClearDuration {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-tab-order`: set a page `/Tabs` order name.
    SetTabOrder {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// `/Tabs` order name (`R`, `C`, `S` or `A`).
        order: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-tab-order`: remove a page `/Tabs` order name.
    ClearTabOrder {
        /// Shared run options.
        run: Run,
        /// Page to update, numbered from 1.
        page: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-additional-actions`: write catalog or page `/AA` from JSON.
    SetAdditionalActions {
        /// Shared run options.
        run: Run,
        /// Zero-based page index, or `None` for the catalog `/AA`.
        page: Option<usize>,
        /// JSON file containing the additional-actions object.
        actions: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-additional-actions`: remove catalog or page `/AA`.
    ClearAdditionalActions {
        /// Shared run options.
        run: Run,
        /// Zero-based page index, or `None` for the catalog `/AA`.
        page: Option<usize>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-collection`: replace catalog `/Collection` from JSON.
    SetCollection {
        /// Shared run options.
        run: Run,
        /// JSON file containing the collection object.
        collection: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-collection`: remove catalog `/Collection`.
    ClearCollection {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-annotation-reply`: point one annotation at another.
    SetAnnotationReply {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Zero-based annotation index.
        annotation: usize,
        /// Zero-based target annotation index.
        target: usize,
        /// `reply` or `group`.
        kind: Option<String>,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-annotation-reply`: remove one annotation's `/IRT` and `/RT`.
    ClearAnnotationReply {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Zero-based annotation index.
        annotation: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-field-options`: replace a choice field's `/Opt` from JSON.
    SetFieldOptions {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// JSON file containing the options array.
        options: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-field-options`: remove a choice field's `/Opt` list.
    ClearFieldOptions {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-field-actions`: replace one field's `/AA` from JSON.
    SetFieldActions {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// JSON file containing the actions object.
        actions: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-field-actions`: remove one field's `/AA` dictionary.
    ClearFieldActions {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-form-calculation-order`: replace `/AcroForm /CO` from a JSON array.
    SetFormCalculationOrder {
        /// Shared run options.
        run: Run,
        /// JSON file containing an array of field names.
        fields: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-form-calculation-order`: remove `/AcroForm /CO`.
    ClearFormCalculationOrder {
        /// Shared run options.
        run: Run,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-field-appearance`: write one widget's `/MK` from JSON.
    SetFieldAppearance {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Zero-based widget index.
        widget: usize,
        /// JSON file containing the appearance object.
        appearance: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `clear-field-appearance`: remove one widget's `/MK` dictionary.
    ClearFieldAppearance {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Zero-based widget index.
        widget: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// `set-optional-content-default`: replace the `/OCProperties /D` default.
    SetOptionalContentDefault {
        run: Run,
        configuration: PathBuf,
        out: PathBuf,
    },
    /// `add-text-field`: create a text field widget from JSON.
    AddTextField {
        run: Run,
        page: usize,
        spec: PathBuf,
        out: PathBuf,
    },
    /// `add-checkbox-field`: create a checkbox field widget from JSON.
    AddCheckboxField {
        run: Run,
        page: usize,
        spec: PathBuf,
        out: PathBuf,
    },
    /// `add-choice-field`: create a choice field widget from JSON.
    AddChoiceField {
        run: Run,
        page: usize,
        spec: PathBuf,
        out: PathBuf,
    },
    /// `add-radio-group`: create a radio button group from JSON.
    AddRadioGroup {
        run: Run,
        page: usize,
        spec: PathBuf,
        out: PathBuf,
    },
    /// `remove-form-field`: remove a form field and its widgets.
    RemoveFormField {
        run: Run,
        field: String,
        out: PathBuf,
    },
    SetAnnotationProperties {
        run: Run,
        page: usize,
        annotation: usize,
        spec: PathBuf,
        out: PathBuf,
    },
    /// Wave 17 document parts, article threads and optional-content authoring.
    Wave17(crate::args_wave17::Wave17Command),
}
