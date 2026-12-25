//! Resolve `/Matrix` entries that may be indirect.

use pdf2::{Dictionary, Document, Object};

use crate::geom::Matrix;

/// A dictionary's `/Matrix` array, resolving an indirect reference first.
pub(crate) fn resolved_matrix(document: &Document, dict: &Dictionary) -> Matrix {
    dict.get(b"Matrix")
        .and_then(|value| resolved_matrix_value(document, value))
        .unwrap_or(Matrix::IDENTITY)
}

/// A matrix array whose indirect array and numeric entries are resolved on demand.
pub(crate) fn resolved_matrix_value(document: &Document, value: &Object) -> Option<Matrix> {
    let object = match value {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    };
    object
        .as_ref()
        .and_then(|object| matrix_array(document, object))
}

fn matrix_array(document: &Document, object: &Object) -> Option<Matrix> {
    let items = object.as_array()?;
    if items.len() < 6 {
        return None;
    }
    let value = |index: usize| {
        let Some(item) = items.get(index) else {
            return 0.0;
        };
        match item {
            Object::Reference(id) => document
                .get_object(*id)
                .ok()
                .and_then(|value| value.as_real())
                .unwrap_or(0.0),
            other => other.as_real().unwrap_or(0.0),
        }
    };
    Some(Matrix::new(
        value(0),
        value(1),
        value(2),
        value(3),
        value(4),
        value(5),
    ))
}
