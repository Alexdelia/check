use std::collections::BTreeMap;
use std::path::PathBuf;

use tree::Stamp;

use crate::{Access, Place, Role, StampTable, Trace};

#[must_use]
pub fn changed_input(
	trace: &Trace,
	first_seen_map: &BTreeMap<PathBuf, Stamp>,
	place: &Place<'_>,
	table: &StampTable,
) -> Option<PathBuf> {
	trace
		.modified_set
		.iter()
		.find(|path| {
			let role = (place.role)(path, Access::Read);
			let is_state = matches!(role, Role::Never | Role::OwnWriteNever(_));
			!is_state && !table.holds_its_content(path, first_seen_map.get(*path))
		})
		.cloned()
}
