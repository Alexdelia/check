use crate::check_table::CheckTable;
use crate::input_line::InputLine;
use crate::path_choice::PathChoice;
use crate::{Check, UnitRule};

const EVERY_FILE: &str = "**";

pub(crate) fn idle_exclude(table: &CheckTable<'_>, check: &Check) -> Option<String> {
	let entry = table
		.entry_map
		.get("exclude")
		.filter(|_| check.unit != UnitRule::File)?;
	let exclude = PathChoice::read(entry).ok()?;
	let default_list: &[&str] = if check.recorded { &[] } else { &[EVERY_FILE] };
	let line = InputLine::instead_of(&exclude, table, default_list);
	Some(format!(
		"{place}: check.{name}: 'exclude' does nothing here, the command is given no files: {text} says which do not count{cause}",
		cause = line.cause,
		name = table.name,
		place = entry.key_place.line_text(),
		text = line.text
	))
}
