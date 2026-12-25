use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Component, Path};

pub(crate) fn found<T>(answer: io::Result<T>) -> io::Result<Option<T>> {
	match answer {
		Ok(value) => Ok(Some(value)),
		Err(cause) if matches!(cause.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(None)
		}
		Err(cause) => Err(cause),
	}
}

pub(crate) fn is_same_file(left: &Metadata, right: &Metadata) -> bool {
	left.dev() == right.dev() && left.ino() == right.ino()
}

pub(crate) fn plain_metadata(place: &Path) -> io::Result<Option<Metadata>> {
	found(fs::symlink_metadata(place)).map(|metadata| metadata.filter(Metadata::is_file))
}

pub(crate) fn project_file(root: &Path, path: &Path) -> io::Result<Option<Metadata>> {
	let mut place = root.to_path_buf();
	let mut last = None;
	for component in path.components() {
		if !matches!(component, Component::CurDir | Component::Normal(_)) {
			return Err(io::Error::new(
				ErrorKind::InvalidInput,
				format!("{path} leaves the project", path = path.display()),
			));
		}
		place.push(component);
		let Some(metadata) = found(fs::symlink_metadata(&place))? else {
			return Ok(None);
		};
		if metadata.is_symlink() {
			return Ok(None);
		}
		last = Some(metadata);
	}
	Ok(last.filter(Metadata::is_file))
}
