use std::fs::metadata;
use std::path::{Path, PathBuf};

use tree::Stamp;

use crate::{Access, Place, Role, Trace};

#[must_use]
pub fn changed_input(trace: &Trace, place: &Place<'_>) -> Option<PathBuf> {
	trace
		.modified_set
		.iter()
		.find(|path| {
			let role = (place.role)(path, Access::Read);
			!matches!(role, Role::Never | Role::OwnWriteNever(_)) && !stays_empty(trace, path)
		})
		.cloned()
}

fn stays_empty(trace: &Trace, path: &Path) -> bool {
	let first = trace.first_seen_map.get(path);
	first.is_some_and(|known| {
		known.is_empty() && metadata(path).is_ok_and(|found| Stamp::of(&found) == *known)
	})
}
