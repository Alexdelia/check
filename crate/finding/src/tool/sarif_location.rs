use std::path::PathBuf;

use crate::source_path::source_path;
use crate::tool::sarif_document::{ArtifactLocation, Run};
use crate::uri::{decoded, file_path};

const BASE_LIMIT: usize = 8;

pub(crate) fn file<'run>(
	run: &'run Run,
	location: &'run ArtifactLocation,
) -> &'run ArtifactLocation {
	let listed = || {
		let index = usize::try_from(location.index?).ok()?;
		run.artifacts.as_ref()?.get(index)?.location.as_ref()
	};
	if location.uri.is_some() {
		location
	} else {
		listed().unwrap_or(location)
	}
}

pub(crate) fn path(run: &Run, location: &ArtifactLocation) -> Option<PathBuf> {
	resolved(run, file(run, location), BASE_LIMIT)
}

pub(crate) fn raw_path(run: &Run, location: &ArtifactLocation) -> Option<PathBuf> {
	source_path(file(run, location).uri.as_deref()?)
}

fn base(run: &Run, location: &ArtifactLocation, limit: usize) -> Option<PathBuf> {
	let left = limit.checked_sub(1)?;
	let known = run
		.original_uri_base_ids
		.get(location.uri_base_id.as_ref()?)?;
	resolved(run, known, left)
}

fn resolved(run: &Run, location: &ArtifactLocation, limit: usize) -> Option<PathBuf> {
	let uri = location.uri.as_deref()?;
	if let Some(absolute) = file_path(uri) {
		return Some(absolute);
	}
	let relative = source_path(&decoded(uri))?;
	Some(match base(run, location, limit) {
		Some(directory) => directory.join(relative),
		None => relative,
	})
}
