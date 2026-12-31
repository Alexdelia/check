use crate::check_table::CheckTable;
use crate::path_choice::PathChoice;
use crate::unit_rule::without;
use crate::{Check, UnitRule};

pub(crate) fn idle_exclude(table: &CheckTable<'_>, check: &Check) -> Option<String> {
	let entry = table
		.entry_map
		.get("exclude")
		.filter(|_| check.unit != UnitRule::File)?;
	let exclude = PathChoice::read(entry).ok()?;
	let mut pattern_list: Vec<String> = table
		.entry_map
		.get("input")
		.and_then(|input| input.glob_list().ok())
		.unwrap_or_else(|| vec!["**".to_owned()]);
	pattern_list.extend(without(&exclude.glob_list));
	Some(format!(
		"{place}: check.{name}: 'exclude' does nothing here, the command is given no files: input = {input} says which do not count",
		input = toml::Value::from(pattern_list),
		name = table.name,
		place = entry.key_place.line_text()
	))
}
