use std::fs::Metadata;
use std::io::{self, ErrorKind};
use std::path::Path;

use tree::Stamp;

use crate::execute_bit::execute_bit_set;
use crate::state::State;

pub(crate) fn is_missing(error: &io::Error) -> bool {
	matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound)
}

pub(crate) fn named_error(path: &Path, error: &io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("{path}: {error}", path = path.display()),
	)
}

pub(crate) fn refused_or(path: &Path, error: &io::Error, metadata: &Metadata) -> io::Result<State> {
	if is_missing(error) {
		Ok(State::Absent)
	} else if error.kind() == ErrorKind::PermissionDenied {
		Ok(if metadata.is_dir() {
			State::UnreadableFolder(execute_bit_set(metadata))
		} else {
			State::UnreadableFile(Stamp::of(metadata))
		})
	} else {
		Err(named_error(path, error))
	}
}

pub(crate) fn unreachable_state(error: &io::Error) -> State {
	if is_missing(error) {
		State::Absent
	} else {
		State::Unreadable
	}
}
