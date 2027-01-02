use setting::{Check, Kind, PartialExclude, UnitRule};

use crate::check_end::{CheckEnd, Verdict};

const HELP: &str = "'exclude' does not reach inside of a judged folder: exclude these files in the configuration of the tool";

pub(crate) fn excluded_help(
	global_exclude: &PartialExclude,
	check: &Check,
	end: &CheckEnd,
) -> Option<&'static str> {
	let judges_folder = check.unit != UnitRule::File && matches!(check.kind, Kind::Command(_));
	let is_excluded = end.verdict == Verdict::Failed
		&& !end.finding_list.is_empty()
		&& end.finding_list.iter().all(|finding| {
			finding.path.as_ref().is_some_and(|path| {
				global_exclude.excludes(path) || check.own_exclude.excludes(path)
			})
		});
	(judges_folder && is_excluded).then_some(HELP)
}
