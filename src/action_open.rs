//! The catalog `/OpenAction` read with the complete structured action model.

use crate::action::Action;
use crate::action_detail::ActionDetail;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// The catalog's `/OpenAction` (§12.3.2) using the complete
    /// [`ActionDetail`] model, including form, `/SetOCGState`, `/GoToE` and
    /// `/GoToDp` actions.
    ///
    /// A destination array, name or string resolves to a [`ActionDetail::Action`]
    /// holding [`Action::GoTo`], just like [`Document::open_action_detail`].
    pub fn open_action_full_detail(&self) -> Result<Option<ActionDetail>> {
        let catalog = self.catalog_dict()?;
        let Some(open) = catalog.get(b"OpenAction") else {
            return Ok(None);
        };
        if matches!(open, Object::Reference(_)) {
            let Some(resolved) = self.resolve_shallow(Some(open))? else {
                return Ok(None);
            };
            return self.open_action_full_value(&resolved);
        }
        self.open_action_full_value(open)
    }

    fn open_action_full_value(&self, open: &Object) -> Result<Option<ActionDetail>> {
        match open {
            Object::Null => Ok(None),
            Object::Array(_) | Object::Name(_) => Ok(Some(ActionDetail::Action(Action::GoTo(
                self.resolve_destination(open)?,
            )))),
            Object::Dictionary(_) => Ok(Some(self.action_full_detail(Some(open))?)),
            Object::String(name) => {
                let destination = Object::Name(crate::caps::text(name)?.into_bytes());
                Ok(Some(ActionDetail::Action(Action::GoTo(
                    self.resolve_destination(&destination)?,
                ))))
            }
            _ => Err(Error::malformed("/OpenAction is not a destination")),
        }
    }
}
