use std::io;
use std::path::PathBuf;

use setting::{Check, Kind};
use workspace::is_in_store;

use crate::check_survey::CheckSurvey;
use crate::part_draft::{PartDraft, part_name};

const ABSENT: &str = "absent";
const OUTSIDE: &str = "outside package";

pub(crate) fn add_outside_package(
	draft: &mut PartDraft,
	survey: &CheckSurvey<'_>,
) -> io::Result<()> {
	let view = survey.survey.view;
	let disk_file = &survey.survey.disk_file;
	for path in outside_list(survey.check) {
		let place = view.place.join(path);
		let text = if !view.is_disk {
			None
		} else if let Some(folder) = disk_file.package(&place)? {
			if folder.is_over_limit {
				draft.leave_unkeyed(Some(path.clone()));
			}
			Some(folder.text)
		} else {
			disk_file.value(&place)?
		};
		let name = part_name(OUTSIDE, path);
		if text.is_some() && !is_in_store(&place) {
			draft.outside.insert(name.clone(), true);
		}
		draft.add(name, text.unwrap_or_else(|| ABSENT.to_owned()));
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
