use toml::Value;

use crate::check_table::CheckTable;
use crate::path_choice::PathChoice;
use crate::pattern::with_other_sign;

const INPUT_KEY: &str = "input";
const STAND_IN: &str = "!<pattern>";

pub(crate) struct InputLine {
	pub cause: &'static str,
	pub text: String,
}

impl InputLine {
	pub(crate) fn instead_of(
		exclude: &PathChoice,
		table: &CheckTable<'_>,
		default_list: &[&str],
	) -> Self {
		let mut pattern_list: Vec<String> = table
			.entry_map
			.get(INPUT_KEY)
			.and_then(|input| input.glob_list().ok())
			.unwrap_or_else(|| default_list.iter().map(|&text| text.to_owned()).collect());
		let turned_list = with_other_sign(&exclude.glob_list);
		let stand_in = (!exclude.regex_list.is_empty()).then(|| STAND_IN.to_owned());
		for pattern in stand_in.into_iter().chain(turned_list) {
			if !pattern_list.contains(&pattern) {
				pattern_list.push(pattern);
			}
		}
		Self {
			cause: cause(exclude),
			text: format!("{INPUT_KEY} = {list}", list = Value::from(pattern_list)),
		}
	}
}

const fn cause(exclude: &PathChoice) -> &'static str {
	if exclude.regex_list.is_empty() {
		""
	} else {
		", with a pattern in place of each regex, 'input' takes none"
	}
}
