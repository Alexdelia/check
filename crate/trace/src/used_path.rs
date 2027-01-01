use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use once::ContentHash;
use tree::Stamp;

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
pub fn used_list(
	trace: &Trace,
	first_seen_map: &BTreeMap<PathBuf, Stamp>,
	place: &Place<'_>,
) -> Vec<UsedPath> {
	let changed_folder_set: BTreeSet<&Path> = trace
		.written_set
		.iter()
		.filter_map(|written| written.parent())
		.collect();
	trace
		.access_map
		.iter()
		.filter(|(path, access)| {
			let is_changed_by_the_run = trace.written_set.contains(*path)
				|| (**access == Access::List && changed_folder_set.contains(path.as_path()));
			let role = (place.role)(path, **access);
			!is_changed_by_the_run && !matches!(role, Role::Never | Role::Repository)
		})
		.map(|(path, access)| UsedPath {
			access: *access,
			first_listing: None,
			first_own: None,
			first_seen: first_seen_map.get(path).copied(),
			path: path.clone(),
		})
		.collect()
}
