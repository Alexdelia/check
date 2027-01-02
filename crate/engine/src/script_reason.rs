use std::collections::BTreeSet;
use std::path::Path;

use finding::Finding;
use plan::{PlanState, PlannedCheck, named_path_list};
use setting::FileRule;

const SEPARATOR: &str = ", ";

pub(crate) fn script_reason(planned: &PlannedCheck, finding_list: &[Finding]) -> Option<String> {
	let PlanState::Ready(ready) = &planned.state else {
		return None;
	};
	let unit_set = ready
		.run_list
		.iter()
		.map(|unit| &unit.subject)
		.chain(ready.failed_list.iter().map(|stored| &stored.subject))
		.filter_map(|subject| subject.path().map(AsRef::as_ref))
		.collect();
	reason_of(&planned.check.file, &unit_set, finding_list)
}

pub(crate) fn reason_of(
	rule: &FileRule,
	unit_set: &BTreeSet<&Path>,
	finding_list: &[Finding],
) -> Option<String> {
	if rule.shebang_list.is_empty() {
		return None;
	}
	let script_set: BTreeSet<&Path> = finding_list
		.iter()
		.filter_map(|finding| finding.path.as_deref())
		.filter(|path| unit_set.contains(path) && !rule.selects(path))
		.collect();
	let name_list = named_path_list(script_set.iter().copied(), SEPARATOR);
	match script_set.len() {
		0 => None,
		1 => Some(format!(
			"{name_list} is judged for its first lines, 'exclude' can leave it out"
		)),
		_ => Some(format!(
			"{name_list} are judged for their first lines, 'exclude' can leave them out"
		)),
	}
}
