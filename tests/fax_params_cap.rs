//! Direct `fax::decode` refuses `/Columns` and `/Rows` that would size
//! per-line buffers for gigabytes before any output is checked.

use pdf2::Error;
use pdf2::fax::{Params, decode};
use std::assert_matches;

#[test]
fn a_billion_column_fax_parameters_are_refused_before_allocating() {
    let params = Params {
        columns: 4_000_000_000,
        ..Params::default()
    };
    let started = std::time::Instant::now();
    let error = decode(&[0xFF; 64], &params, 1 << 20).expect_err("implausible /Columns");
    assert_matches!(
        error,
        Error::Malformed { what, .. } if what.contains("implausibly large"),
        "{error}"
    );
    assert!(
        started.elapsed().as_secs_f64() < 1.0,
        "refused before allocating: {:?}",
        started.elapsed()
    );
}

#[test]
fn an_implausible_fax_row_count_is_refused() {
    let params = Params {
        rows: 4_000_000_000,
        ..Params::default()
    };
    let error = decode(&[0xFF; 64], &params, 1 << 20).expect_err("implausible /Rows");
    assert_matches!(
        error,
        Error::Malformed { what, .. } if what.contains("implausibly large"),
        "{error}"
    );
}
