use std::collections::BTreeSet;
use std::path::PathBuf;

use setting::{Check, UnitRule};

const EVERY_FILE: &str = "**";
const NAMED_LIMIT: usize = 3;

pub(crate) fn left_out_text(check: &Check, path_set: &BTreeSet<PathBuf>) -> String {
	if check.recorded {
		return format!("input = {list}", list = pattern_text(None, "!", path_set));
	}
	if check.preset.is_none() || check.unit == UnitRule::File {
		return format!("exclude = {list}", list = pattern_text(None, "", path_set));
	}
	let every_file = check
		.input
		.as_ref()
		.is_some_and(|rule| rule.pattern_list.iter().any(|text| text == EVERY_FILE))
		.then_some(EVERY_FILE);
	format!(
		"input = {list}",
		list = pattern_text(every_file, "!", path_set)
	)
}

fn pattern_text(first: Option<&str>, sign: &str, path_set: &BTreeSet<PathBuf>) -> String {
	let named = path_set
		.iter()
		.take(NAMED_LIMIT)
		.map(|path| format!("{sign}{path}", path = path.display()));
	let mut pattern_list: Vec<String> = first
		.map(str::to_owned)
		.into_iter()
		.chain(named)
		.map(|pattern| format!("{pattern:?}"))
		.collect();
	if path_set.len() > NAMED_LIMIT {
		pattern_list.push("..".to_owned());
	}
	format!("[{pattern_list}]", pattern_list = pattern_list.join(", "))
}
