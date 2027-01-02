use crate::check_table::CheckTable;
use crate::input_line::InputLine;
use crate::key::gone;
use crate::path_choice::PathChoice;
use crate::{Check, UnitRule};

const EVERY_FILE: &str = "**";
const EXCLUDE: &str = "exclude";

pub(crate) fn idle_exclude(table: &CheckTable<'_>, check: &Check) -> Option<String> {
	let entry = table
		.entry_map
		.get(EXCLUDE)
		.filter(|_| check.unit == UnitRule::Project)?;
	let exclude = PathChoice::read(entry).ok()?;
	let default_list: &[&str] = if check.recorded { &[] } else { &[EVERY_FILE] };
	let line = InputLine::instead_of(&exclude, table, default_list);
	Some(format!(
		"{place}: check.{name}: '{EXCLUDE}' does nothing here, {goes}: {text} says which do not count{cause}",
		cause = line.cause,
		goes = gone(EXCLUDE),
		name = table.name,
		place = entry.key_place.line_text(),
		text = line.text
	))
}
