use crate::SettingError;
use crate::check_table::CheckTable;
use crate::entry::Entry;

const ORIGIN_KEY_LIST: [&str; 3] = ["command", "format", "preset"];

pub(crate) fn reject_conflict(table: &CheckTable<'_>) -> Result<(), SettingError> {
	let mut given_list = ORIGIN_KEY_LIST
		.iter()
		.filter_map(|&key| table.entry_map.get(key));
	let Some(first) = given_list.next() else {
		return Ok(());
	};
	if let Some(second) = given_list.next() {
		return Err(two_origin(table.name, first, second));
	}
	match table.listed.as_ref() {
		Some(listing) if first.value.get_ref().as_str() != Some(table.name) => {
			Err(listed_origin(table.name, listing, first))
		}
		_ => Ok(()),
	}
}

fn another_name(name: &str) -> String {
	format!("give this check another name, 'enable = false' under [check.{name}] drops the other")
}

fn listed_origin(name: &str, listing: &Entry<'_>, given: &Entry<'_>) -> SettingError {
	let message = format!(
		"'{name}' is in the list 'preset', its table cannot give '{key}'",
		key = given.key
	);
	let listing_rank = listing.key_place.source.rank;
	let given_rank = given.key_place.source.rank;
	if listing_rank == given_rank {
		return given
			.key_error(message)
			.with_help("take it out of the list 'preset' or give this check another name");
	}
	if listing_rank < given_rank {
		return given.key_error(message).with_help(format!(
			"the list is in {place}, {advice}",
			advice = another_name(name),
			place = listing.place().line_text()
		));
	}
	listing.error(message).with_help(format!(
		"'{key}' is given in {place}, take '{name}' out of this list, a table with another name can give preset = \"{name}\"",
		key = given.key,
		place = given.key_place.line_text()
	))
}

fn two_origin(name: &str, first: &Entry<'_>, second: &Entry<'_>) -> SettingError {
	let message = format!(
		"check '{name}' has both '{first}' and '{second}'",
		first = first.key,
		second = second.key
	);
	let first_rank = first.key_place.source.rank;
	let second_rank = second.key_place.source.rank;
	if first_rank == second_rank {
		return second.key_error(message).with_help("keep 1 of them");
	}
	let (earlier, later) = if first_rank < second_rank {
		(first, second)
	} else {
		(second, first)
	};
	later.key_error(message).with_help(format!(
		"'{key}' is given in {place}, {advice}",
		advice = another_name(name),
		key = earlier.key,
		place = earlier.key_place.line_text()
	))
}
