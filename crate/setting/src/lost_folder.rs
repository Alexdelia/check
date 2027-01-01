use crate::check_table::CheckTable;
use crate::config_name::ConfigName;
use crate::entry::Entry;
use crate::project_view::ProjectView;
use crate::taken_folder::{taken_folder_set, takes_any_name};
use crate::{Check, UnitRule};

const EXCLUDE: &str = "exclude";

pub(crate) fn lost_folder(
	table: &CheckTable<'_>,
	check: &Check,
	global_list: &[Entry<'_>],
	project: &ProjectView<'_>,
) -> Option<String> {
	let UnitRule::Directory(unit) = &check.unit else {
		return None;
	};
	if !check.folder_set.is_empty() {
		return None;
	}
	let lost = taken_folder_set(&check.file, &unit.marker_list, project).pop_first()?;
	let entry = table
		.entry_map
		.get(EXCLUDE)
		.filter(|_| takes_any_name(lost, |path| check.file.excludes_by_itself(path)))
		.or_else(|| global_list.first())?;
	let marker_list: Vec<&str> = unit.marker_list.iter().map(ConfigName::name).collect();
	Some(format!(
		"{place}: check.{name}: '{EXCLUDE}' takes away every folder with {marker}: nothing is judged",
		marker = marker_list.join(", "),
		name = check.name,
		place = entry.key_place.line_text()
	))
}
