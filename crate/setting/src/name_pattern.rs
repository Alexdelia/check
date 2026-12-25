use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use regex::bytes::Regex;

const NAME_LIMIT: usize = 2000;
const PLACEHOLDER_END: u8 = b'}';
const PLACEHOLDER_START: u8 = b'{';
const QUOTE_PATTERN: &str = "[\"'\n]";
const SOME_QUOTE_PATTERN: &str = "[\"'\n]|/\\{";

pub(crate) fn matches_built_name(built: &[u8], name: &OsStr) -> bool {
	let Some(start) = built.iter().position(|&byte| byte == PLACEHOLDER_START) else {
		return false;
	};
	let Some(end) = built.iter().rposition(|&byte| byte == PLACEHOLDER_END) else {
		return false;
	};
	let before = built.get(..start).unwrap_or_default();
	let after = built.get(end.saturating_add(1)..).unwrap_or_default();
	let whole = name.as_bytes();
	!after.is_empty() && whole.starts_with(before) && whole.ends_with(after)
}

pub(crate) fn quoted_end<'name>(
	name_list: impl Iterator<Item = &'name [u8]>,
	candidate_list: &[&Path],
	folder_list: impl Iterator<Item = &'name Path>,
) -> Option<Regex> {
	let literal_list = alternative(name_list)?;
	let ending_list = candidate_list
		.iter()
		.filter_map(|path| path.extension())
		.map(OsStr::as_bytes)
		.collect::<BTreeSet<_>>();
	let folder_name_list = folder_list
		.filter_map(Path::file_name)
		.map(OsStr::as_bytes)
		.collect::<BTreeSet<_>>();
	if literal_list.len() > NAME_LIMIT {
		return Regex::new(SOME_QUOTE_PATTERN).ok();
	}
	let mut pattern_list = vec![format!(
		"(?:{any_name})/?{QUOTE_PATTERN}",
		any_name = literal_list.join("|")
	)];
	pattern_list.extend(alternative(ending_list.into_iter()).map(|literal| {
		format!(
			"\\}}\\.(?:{any_ending}){QUOTE_PATTERN}",
			any_ending = literal.join("|")
		)
	}));
	pattern_list.extend(
		alternative(folder_name_list.into_iter())
			.map(|literal| format!("(?:{any_folder})/\\{{", any_folder = literal.join("|"))),
	);
	Regex::new(&pattern_list.join("|"))
		.or_else(|_| Regex::new(SOME_QUOTE_PATTERN))
		.ok()
}

fn alternative<'name>(name_list: impl Iterator<Item = &'name [u8]>) -> Option<Vec<String>> {
	let literal_list: Vec<String> = name_list
		.filter_map(|name| str::from_utf8(name).ok())
		.map(regex::escape)
		.collect();
	(!literal_list.is_empty()).then_some(literal_list)
}
