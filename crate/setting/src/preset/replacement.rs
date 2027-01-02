use crate::SettingError;
use crate::entry::Entry;
use crate::key::KeyPlace;
use crate::merged::section;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Replacement {
	pub id_list: Vec<String>,
	pub source_list: Vec<String>,
}

pub(super) fn replacement_list(entry: &Entry<'_>) -> Result<Vec<Replacement>, SettingError> {
	entry
		.element_list("a list of tables")?
		.iter()
		.map(replacement)
		.collect()
}

fn replacement(entry: &Entry<'_>) -> Result<Replacement, SettingError> {
	let mut found = Replacement::default();
	for (key, value) in section(entry, KeyPlace::Replacement)? {
		if key == "id" {
			found.id_list = value.filled_string_list()?;
		} else {
			found.source_list = value.filled_string_list()?;
		}
	}
	for (key, is_absent) in [
		("id", found.id_list.is_empty()),
		("source", found.source_list.is_empty()),
	] {
		if is_absent {
			return Err(entry.error(format!("each of 'replaces' needs '{key}'")));
		}
	}
	Ok(found)
}
