use std::collections::BTreeSet;
use std::path::PathBuf;

use setting::{Check, UnitRule};

const EVERY_FILE: &str = "**";
const NAMED_LIMIT: usize = 3;

pub(crate) fn left_out_text(check: &Check, path_set: &BTreeSet<PathBuf>) -> String {
	if !is_read(check, path_set) {
		return format!(
			"[check.{name}] exclude = {list}",
			list = pattern_text(&[], "", path_set),
			name = check.name
		);
	}
	format!(
		"[check.{name}] input = {list}",
		list = pattern_text(&kept_list(check), "!", path_set),
		name = check.name
	)
}

fn is_read(check: &Check, path_set: &BTreeSet<PathBuf>) -> bool {
	let reads = |path: &PathBuf| {
		check
			.input
			.as_ref()
			.is_some_and(|rule| rule.selects_kept(path))
	};
	check.unit != UnitRule::File || (check.preset.is_none() && path_set.iter().any(reads))
}

fn kept_list(check: &Check) -> Vec<&str> {
	let given_iter = check
		.input
		.iter()
		.filter(|_| !check.recorded)
		.flat_map(|rule| &rule.pattern_list)
		.map(String::as_str);
	if check.preset.is_none() {
		given_iter.collect()
	} else {
		given_iter.filter(|text| *text == EVERY_FILE).collect()
	}
}

fn pattern_text(first_list: &[&str], sign: &str, path_set: &BTreeSet<PathBuf>) -> String {
	let named = path_set
		.iter()
		.take(NAMED_LIMIT)
		.map(|path| format!("{sign}{path}", path = path.display()));
	let mut pattern_list: Vec<String> = first_list
		.iter()
		.map(|&text| text.to_owned())
		.chain(named)
		.map(|pattern| format!("{pattern:?}"))
		.collect();
	if path_set.len() > NAMED_LIMIT {
		pattern_list.push("..".to_owned());
	}
	format!("[{pattern_list}]", pattern_list = pattern_list.join(", "))
}
