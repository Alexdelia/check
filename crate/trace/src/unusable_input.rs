use std::io::{self, ErrorKind};
use std::path::Path;

use crate::state::State;

pub(crate) fn changed_under_another_name(path: &Path) -> io::Error {
	io::Error::new(
		ErrorKind::InvalidData,
		format!(
			"{path}: changed by the run under another name",
			path = path.display()
		),
	)
}

pub(crate) fn unusable_input(path: &Path, state: &State) -> io::Error {
	let (kind, reason) = if state.is_unreadable() {
		(ErrorKind::PermissionDenied, "cannot be read")
	} else {
		(ErrorKind::NotFound, "changed since the program used it")
	};
	io::Error::new(kind, format!("{path}: {reason}", path = path.display()))
}
