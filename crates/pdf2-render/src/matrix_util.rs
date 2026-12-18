//! Resolve `/Matrix` entries that may be indirect.

use pdf2::{Dictionary, Document, Object};

use crate::geom::Matrix;

/// A dictionary's `/Matrix` array, resolving an indirect reference first.
pub(crate) fn resolved_matrix(document: &Document, dict: &Dictionary) -> Matrix {
    let Some(value) = dict.get(b"Matrix") else {
        return Matrix::IDENTITY;
    };
    let object = match value {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    };
    object
        .as_ref()
        .and_then(matrix_array)
        .unwrap_or(Matrix::IDENTITY)
}

fn matrix_array(object: &Object) -> Option<Matrix> {
    let items = object.as_array()?;
    if items.len() < 6 {
        return None;
    }
    let value = |index: usize| items.get(index).and_then(Object::as_real).unwrap_or(0.0);
    Some(Matrix::new(
        value(0),
        value(1),
        value(2),
        value(3),
        value(4),
        value(5),
    ))
}
