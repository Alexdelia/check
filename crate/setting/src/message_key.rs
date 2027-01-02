use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::origin::Origin;
use crate::{SettingError, Stage};

const REFUSED_LIST: [&str; 7] = [
	"batch", "cache", "exclude", "file", "fix", "input", "marker",
];

pub(crate) fn judges_message(value: &CheckValue, origin: &Origin<'_>) -> bool {
	value.stage == Some(Stage::Message) && matches!(origin, Origin::Command(_))
}

pub(crate) fn verify_message_key(
	table: &CheckTable<'_>,
	value: &CheckValue,
	origin: &Origin<'_>,
) -> Result<(), SettingError> {
	if !judges_message(value, origin) {
		return Ok(());
	}
	let refused = REFUSED_LIST
		.iter()
		.find_map(|name| table.entry_map.get(name));
	refused.map_or(Ok(()), |entry| {
		Err(entry
			.key_error(format!(
				"key '{key}' has no meaning on '{name}', which judges the commit message",
				key = entry.key,
				name = table.name
			))
			.with_help(
				"the file of the message is '{file}' or the last word, and it is judged at every commit",
			))
	})
}
