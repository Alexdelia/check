use crate::Check;
use crate::check_table::CheckTable;
use crate::input_value::InputValue;
use crate::key::gone;

const INPUT: &str = "input";

pub(crate) fn idle_input(table: &CheckTable<'_>, check: &Check) -> Option<String> {
	let entry = table.entry_map.get(INPUT).filter(|entry| {
		check.recorded && matches!(InputValue::read(entry), Ok(InputValue::Recorded))
	})?;
	Some(format!(
		"{place}: check.{name}: {INPUT} = \"recorded\" {goes}, take it out",
		goes = gone(INPUT),
		name = table.name,
		place = entry.key_place.line_text()
	))
}
