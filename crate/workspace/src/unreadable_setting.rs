use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;

use tree::WorktreeListing;

use crate::open_error::OpenErrorKind;
use crate::setting_choice::SettingChoice;
use crate::{OpenError, OpenRequest, ProjectPlace, Target, View};

pub(crate) fn unreadable_setting(
	place: &ProjectPlace,
	directory: &Path,
	request: &OpenRequest,
) -> Option<OpenError> {
	if !matches!(request.target, Target::Message(_) | Target::Worktree) {
		return None;
	}
	let chosen = SettingChoice {
		directory,
		request,
		view: View::of(place, &WorktreeListing::default(), true),
	}
	.chosen()
	.ok()?;
	let error = File::open(place.root.join(&chosen.file.path)).err()?;
	(error.kind() != ErrorKind::NotFound).then(|| OpenError {
		kind: OpenErrorKind::Setting,
		..OpenError::file(&chosen.file.path, &error)
	})
}
