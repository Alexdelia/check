use std::io;
use std::path::PathBuf;

use setting::{Check, Kind};

use crate::check_survey::CheckSurvey;
use crate::part_draft::{PartDraft, part_name};

const ABSENT: &str = "absent";
const OUTSIDE: &str = "outside package";

pub(crate) fn add_outside_package(
	draft: &mut PartDraft,
	survey: &CheckSurvey<'_>,
) -> io::Result<()> {
	for path in outside_list(survey.check) {
		let view = survey.survey.view;
		let found = if view.is_disk {
			survey.survey.disk_file.package(&view.place.join(path))?
		} else {
			None
		};
		if found.as_ref().is_some_and(|folder| folder.is_over_limit) {
			draft.leave_unkeyed(Some(path.clone()));
		}
		draft.add(
			part_name(OUTSIDE, path),
			found.map_or_else(|| ABSENT.to_owned(), |folder| folder.text),
		);
	}
	Ok(())
}

fn outside_list(check: &Check) -> &[PathBuf] {
	match &check.kind {
		Kind::Command(command) => &command.outside_list,
		Kind::Test(rule) => &rule.outside_list,
		Kind::Format(_) | Kind::Policy(_) => &[],
	}
}
