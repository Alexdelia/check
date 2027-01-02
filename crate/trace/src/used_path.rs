use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use once::ContentHash;
use tree::Stamp;

use crate::witness::is_folder;
use crate::{Access, Place, Role, Trace};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsedPath {
	pub access: Access,
	pub first_listing: Option<ContentHash>,
	pub first_own: Option<Stamp>,
	pub first_seen: Option<Stamp>,
	pub path: PathBuf,
}

#[must_use]
pub fn used_list(trace: &Trace, started: SystemTime, place: &Place<'_>) -> Vec<UsedPath> {
	let changed_folder_set: BTreeSet<&Path> = trace
		.written_set
		.iter()
		.filter_map(|written| written.parent())
		.collect();
	let proves_content = |stamp: &Stamp| is_folder(stamp) || stamp.is_old_at(started);
	trace
		.access_map
		.iter()
		.filter(|(path, access)| {
			let is_changed_by_the_run = trace.written_set.contains(*path)
				|| (**access == Access::List && changed_folder_set.contains(path.as_path()));
			let role = (place.role)(path, **access);
			!is_changed_by_the_run && role != Role::Never
		})
		.map(|(path, access)| UsedPath {
			access: *access,
			first_listing: trace.first_listing_map.get(path).copied(),
			first_own: trace.first_own_map.get(path).copied(),
			first_seen: trace
				.first_seen_map
				.get(path)
				.copied()
				.filter(proves_content),
			path: path.clone(),
		})
		.collect()
}
