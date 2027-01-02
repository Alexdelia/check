use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tree::Stamp;

use crate::witness::is_folder;
use crate::{Access, FirstListing, Place, Role, Trace};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsedPath {
	pub access: Access,
	pub first_listing: Option<FirstListing>,
	pub first_own: Option<Stamp>,
	pub first_seen: Option<Stamp>,
	pub path: PathBuf,
}

#[derive(Debug)]
struct OwnName(BTreeMap<PathBuf, BTreeSet<OsString>>);

impl OwnName {
	fn first_listing(&self, trace: &Trace, folder: &Path) -> Option<FirstListing> {
		let real = real_folder(folder);
		let listing_map = &trace.first_listing_map;
		let table = listing_map.get(folder).or_else(|| listing_map.get(&real))?;
		Some(FirstListing {
			own_name_set: self.0.get(&real).cloned().unwrap_or_default(),
			table: table.clone(),
		})
	}

	fn of(trace: &Trace) -> Self {
		let mut real_map: BTreeMap<&Path, PathBuf> = BTreeMap::new();
		let mut name_map: BTreeMap<PathBuf, BTreeSet<OsString>> = BTreeMap::new();
		for written in &trace.written_set {
			if let (Some(folder), Some(name)) = (written.parent(), written.file_name()) {
				let real = real_map
					.entry(folder)
					.or_insert_with(|| real_folder(folder))
					.clone();
				let _: bool = name_map.entry(real).or_default().insert(name.to_owned());
			}
		}
		Self(name_map)
	}
}

#[must_use]
pub fn used_list(trace: &Trace, started: SystemTime, place: &Place<'_>) -> Vec<UsedPath> {
	let own_name = OwnName::of(trace);
	let proves_content = |stamp: &Stamp| is_folder(stamp) || stamp.is_old_at(started);
	trace
		.access_map
		.iter()
		.filter(|(path, access)| {
			!trace.written_set.contains(*path) && (place.role)(path, **access) != Role::Never
		})
		.map(|(path, access)| UsedPath {
			access: *access,
			first_listing: (*access == Access::List)
				.then(|| own_name.first_listing(trace, path))
				.flatten(),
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

fn real_folder(folder: &Path) -> PathBuf {
	fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf())
}
