use std::path::Path;

use capture::Capture;
use tree::Git;

use crate::OpenError;

#[must_use]
pub fn repository_error(capture: &dyn Capture, directory: &Path) -> Option<OpenError> {
	match Git::discover(capture, directory) {
		Ok(Some(_)) => None,
		Ok(None) => Some(without_repository()),
		Err(error) => Some(error.into()),
	}
}

pub(crate) fn without_repository() -> OpenError {
	OpenError::usage("no git repository here")
}
