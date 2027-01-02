use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use crate::execute_bit::execute_bit_set_of_git;
use crate::project_root::ProjectRoot;
use crate::way::WayTable;
use crate::{Access, Place, Role, Trace};

pub fn foreign_input(trace: &Trace, place: &Place<'_>) -> io::Result<Option<PathBuf>> {
	let root = ProjectRoot::of(place);
	let mut way_table = WayTable::default();
	for (path, access) in &trace.access_map {
		if *access == Access::Absent {
			continue;
		}
		let end = way_table.through(path).end;
		for used in [path, &end] {
			if let Role::Foreign(name) = (place.role)(used, *access)
				&& let Some(metadata) = regular_metadata(used)
				&& !is_the_judged_one(used, &metadata, &name, place, &root)?
			{
				return Ok(Some(name));
			}
		}
	}
	Ok(None)
}

pub(crate) fn is_the_judged_one(
	absolute: &Path,
	metadata: &Metadata,
	name: &Path,
	place: &Place<'_>,
	root: &ProjectRoot,
) -> io::Result<bool> {
	let judged = root.path(name);
	let Some(own) = regular_metadata(&judged) else {
		return Ok(false);
	};
	if execute_bit_set_of_git(&own) != execute_bit_set_of_git(metadata) {
		return Ok(false);
	}
	let own_content = (place.content)(&judged, &own)?;
	Ok((place.content)(absolute, metadata).is_ok_and(|content| content == own_content))
}

pub(crate) fn regular_metadata(path: &Path) -> Option<Metadata> {
	fs::metadata(path).ok().filter(Metadata::is_file)
}
