use std::path::PathBuf;

use crate::{Access, Place, Role, Trace};

#[must_use]
pub fn changed_input(trace: &Trace, place: &Place<'_>) -> Option<PathBuf> {
	trace
		.modified_set
		.iter()
		.find(|path| {
			let role = (place.role)(path, Access::Read);
			!matches!(role, Role::Never | Role::OwnWriteNever(_))
		})
		.cloned()
}
