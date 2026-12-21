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
}
