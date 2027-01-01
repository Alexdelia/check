use toml::Value;

use crate::check_table::CheckTable;
use crate::path_choice::PathChoice;
use crate::pattern::is_negated;

const INPUT_KEY: &str = "input";
const STAND_IN: &str = "!<pattern>";

pub(crate) struct InputLine {
	pub cause: String,
	pub text: String,
}

impl InputLine {
	pub(crate) fn instead_of(
		exclude: &PathChoice,
		table: &CheckTable<'_>,
		default_list: &[&str],
	) -> Self {
		let kept = exclude.glob_list.iter().find(|text| is_negated(text));
		let mut pattern_list: Vec<String> = table
			.entry_map
			.get(INPUT_KEY)
			.and_then(|input| input.glob_list().ok())
			.unwrap_or_else(|| default_list.iter().map(|&text| text.to_owned()).collect());
		let taken_iter = exclude
			.glob_list
			.iter()
			.filter(|_| kept.is_none())
			.map(|text| format!("!{text}"));
		let stand_in = (!exclude.is_plain()).then(|| STAND_IN.to_owned());
		for pattern in taken_iter.chain(stand_in) {
			if !pattern_list.contains(&pattern) {
				pattern_list.push(pattern);
			}
		}
		Self {
			cause: cause(exclude, kept),
			text: format!("{INPUT_KEY} = {list}", list = Value::from(pattern_list)),
		}
	}
}

fn cause(exclude: &PathChoice, kept: Option<&String>) -> String {
	let of_regex = (!exclude.regex_list.is_empty())
		.then(|| ", with a pattern in place of each regex, 'input' takes none".to_owned());
	let of_kept = kept.map(|text| {
		format!(
			", with patterns that do not match '{path}', 'input' gives nothing back",
			path = text.trim_start_matches('!')
		)
	});
	of_regex.into_iter().chain(of_kept).collect()
}
