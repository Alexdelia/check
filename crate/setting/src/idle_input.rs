use crate::Check;
use crate::check_table::CheckTable;
use crate::input_value::InputValue;

pub(crate) fn idle_input(table: &CheckTable<'_>, check: &Check) -> Option<String> {
	let entry = table.entry_map.get("input").filter(|entry| {
		check.recorded && matches!(InputValue::read(entry), Ok(InputValue::Recorded))
	})?;
	Some(format!(
		"{place}: check.{name}: input = \"recorded\" is the default now, take it out",
		name = table.name,
		place = entry.key_place.line_text()
	))
}
