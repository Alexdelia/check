use crate::check_table::CheckTable;
use crate::closest::distance;
use crate::entry::Entry;
use crate::{FILE_PLACEHOLDER, ROOT_PLACEHOLDER, SettingError, VARIANT_PLACEHOLDER};

const OWN_ARGUMENT: &str = "must be an argument of its own";
const PLACEHOLDER_LIST: [&str; 3] = [FILE_PLACEHOLDER, ROOT_PLACEHOLDER, VARIANT_PLACEHOLDER];
const TEMPORARY_PLACEHOLDER: &str = "{tmp}";

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlaceholderRule {
	pub file: Option<&'static str>,
	pub variant: Option<&'static str>,
}

impl PlaceholderRule {
	pub(crate) fn verify(self, table: &CheckTable<'_>, key: &str) -> Result<(), SettingError> {
		let Some(entry) = table.entry_map.get(key) else {
			return Ok(());
		};
		argument_list(entry)?
			.iter()
			.try_for_each(|argument| self.verify_argument(&argument.0, &argument.1))
	}

	fn verify_argument(self, argument: &Entry<'_>, text: &str) -> Result<(), SettingError> {
		for placeholder in placeholder_list(text) {
			let refusal = match placeholder.as_str() {
				FILE_PLACEHOLDER => self.file,
				VARIANT_PLACEHOLDER => self
					.variant
					.or_else(|| (text != VARIANT_PLACEHOLDER).then_some(OWN_ARGUMENT)),
				_ => None,
			};
			if let Some(cause) = refusal {
				return Err(argument.error(format!("'{placeholder}' {cause}")));
			}
			if placeholder == TEMPORARY_PLACEHOLDER {
				return Err(argument
					.error(format!(
						"'{TEMPORARY_PLACEHOLDER}' is only filled in the values of 'env'"
					))
					.with_help(format!(
						"give the folder through a variable: env = {{ TMPDIR = \"{TEMPORARY_PLACEHOLDER}\" }}"
					)));
			}
			if let Some(known) = misspelled(&placeholder) {
				return Err(argument
					.error(format!("unknown placeholder '{placeholder}'"))
					.with_help(format!("did you mean '{known}'?")));
			}
		}
		Ok(())
	}
}

pub(crate) fn embedded_file(argv: &[String]) -> Option<&str> {
	argv.iter()
		.enumerate()
		.find(|&(position, argument)| {
			argument.contains(FILE_PLACEHOLDER) && (position == 0 || argument != FILE_PLACEHOLDER)
		})
		.map(|(_, argument)| argument.as_str())
}

pub(crate) fn runs_per_file(argv: &[String]) -> bool {
	embedded_file(argv).is_some()
}

fn argument_list<'text>(entry: &Entry<'text>) -> Result<Vec<(Entry<'text>, String)>, SettingError> {
	let mut found = Vec::new();
	for element in entry.element_list("a list of strings")? {
		if element.value.get_ref().is_array() {
			for inner in element.element_list("a list of strings")? {
				found.push((inner, inner.string()?));
			}
		} else {
			found.push((element, element.string()?));
		}
	}
	Ok(found)
}

fn misspelled(placeholder: &str) -> Option<&'static str> {
	PLACEHOLDER_LIST
		.into_iter()
		.find(|known| distance(placeholder, known) == 1)
}

fn placeholder_list(text: &str) -> Vec<String> {
	text.split('{')
		.skip(1)
		.filter_map(|rest| rest.split_once('}'))
		.map(|(word, _)| format!("{{{word}}}"))
		.collect()
}
