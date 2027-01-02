use std::path::PathBuf;

use setting::{Check, Kind, PartialExclude, UnitRule};

use crate::check_end::{CheckEnd, Verdict};

const HELP: &str = "'exclude' does not reach inside of a judged folder: leave these files out or allow the finding, in the configuration of the tool or in the file itself";

pub(crate) fn excluded_help(
	global_exclude: &PartialExclude,
	check: &Check,
	end: &CheckEnd,
) -> Option<&'static str> {
	let is_in_excluded_file = |path: &PathBuf| {
		!check.folder_set.contains(path)
			&& (global_exclude.excludes(path) || check.own_exclude.excludes(path))
	};
	let judges_folder = check.unit != UnitRule::File && matches!(check.kind, Kind::Command(_));
	let is_excluded = end.verdict == Verdict::Failed
		&& !end.finding_list.is_empty()
		&& end
			.finding_list
			.iter()
			.all(|finding| finding.path.as_ref().is_some_and(is_in_excluded_file));
	(judges_folder && is_excluded).then_some(HELP)
}
