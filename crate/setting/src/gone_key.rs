use crate::check_table::CheckTable;
use crate::idle_exclude::idle_exclude;
use crate::idle_input::idle_input;
use crate::key::gone;
use crate::{Check, Kind};

const SLOT: &str = "slot";

pub(crate) fn gone_key_list(table: &CheckTable<'_>, check: &Check) -> Vec<String> {
	idle_exclude(table, check)
		.into_iter()
		.chain(idle_input(table, check))
		.chain(idle_slot(table, check))
		.collect()
}

pub(crate) const fn shares_free_slot(kind: &Kind) -> bool {
	match kind {
		Kind::Command(command) => command.compiles,
		Kind::Format(_) | Kind::Policy(_) => false,
		Kind::Test(_) => true,
	}
}

fn idle_slot(table: &CheckTable<'_>, check: &Check) -> Option<String> {
	let entry = table
		.entry_map
		.get(SLOT)
		.filter(|_| shares_free_slot(&check.kind))?;
	Some(format!(
		"{place}: check.{name}: '{SLOT}' does nothing here, {cause}: take it out",
		cause = gone(SLOT),
		name = table.name,
		place = entry.key_place.line_text()
	))
}
