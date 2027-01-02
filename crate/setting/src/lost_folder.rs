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
	let lost_set = taken_folder_set(&check.file, unit, project);
	if lost_set.is_empty() {
		return None;
	}
	let takes_one = lost_set
		.iter()
		.any(|folder| takes_any_name(folder, |path| check.own_exclude.excludes(path)));
	let own = table.entry_map.get(EXCLUDE);
	let entry = own
		.filter(|_| takes_one)
		.or_else(|| global_list.first())
		.or(own)?;
	let marker_list: Vec<&str> = unit.marker_list.iter().map(ConfigName::name).collect();
	Some(format!(
		"{place}: check.{name}: '{EXCLUDE}' takes away every folder with {marker}: nothing is judged",
		marker = marker_list.join(", "),
		name = check.name,
		place = entry.key_place.line_text()
	))
}
