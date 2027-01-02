use std::fs::{metadata, symlink_metadata};
use std::path::{Path, PathBuf};

use tree::Stamp;

use crate::{Access, Place, Role, Trace};

#[must_use]
pub fn changed_input(
	trace: &Trace,
	place: &Place<'_>,
	is_tracked: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
	let changed_list: Vec<&PathBuf> = trace
		.modified_set
		.iter()
		.filter(|path| {
			let role = (place.role)(path, Access::Read);
			!matches!(
				role,
				Role::Never | Role::OwnWriteLeft(_) | Role::OwnWriteNever(_)
			) && !stays_empty(trace, path)
				&& (is_tracked(path) || !is_left_anew(trace, path))
		})
		.collect();
	let first = *changed_list.first()?;
	let folder = first.parent().filter(|folder| {
		let beside = changed_list
			.iter()
			.filter(|path| path.parent() == Some(folder));
		let is_state = matches!(
			(place.role)(folder, Access::List),
			Role::Environment(_) | Role::OwnWriteLeft(_) | Role::OwnWriteNever(_)
		);
		is_state && beside.count() > 1
	});
	Some(folder.map_or_else(|| first.clone(), Path::to_path_buf))
}

fn is_left_anew(trace: &Trace, path: &Path) -> bool {
	trace.overwritten_set.contains(path)
		&& symlink_metadata(path).is_ok_and(|found| found.is_file())
}

fn stays_empty(trace: &Trace, path: &Path) -> bool {
	let first = trace.first_seen_map.get(path);
	first.is_some_and(|known| {
		known.is_empty() && metadata(path).is_ok_and(|found| Stamp::of(&found) == *known)
	})
}
