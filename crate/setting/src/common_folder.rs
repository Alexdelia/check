use std::path::{Path, PathBuf};

use crate::pattern::is_negated;

const CURRENT_FOLDER: &str = ".";
const SEPARATOR: char = '/';
const SIGN_LIST: [char; 8] = ['*', ',', '?', '[', '\\', ']', '{', '}'];

pub(crate) fn common_folder(include: &[String]) -> Option<PathBuf> {
	include
		.iter()
		.filter(|text| !is_negated(text))
		.map(|text| folder(text))
		.reduce(|known, other| shared(&known?, &other?))
		.flatten()
}

fn folder(text: &str) -> Option<PathBuf> {
	let named = text.strip_suffix(SEPARATOR).unwrap_or(text);
	if !named.contains(SEPARATOR) {
		return None;
	}
	let part_list: Vec<&str> = named
		.strip_prefix(SEPARATOR)
		.unwrap_or(named)
		.split(SEPARATOR)
		.collect();
	let literal_count = part_list.iter().take_while(|part| is_literal(part)).count();
	let names_a_file = literal_count == part_list.len() && !text.ends_with(SEPARATOR);
	let folder: PathBuf = part_list
		.into_iter()
		.take(literal_count.saturating_sub(usize::from(names_a_file)))
		.collect();
	(!folder.as_os_str().is_empty()).then_some(folder)
}

fn is_literal(part: &str) -> bool {
	!part.is_empty() && !part.contains(SIGN_LIST) && part != CURRENT_FOLDER
}

fn shared(left: &Path, right: &Path) -> Option<PathBuf> {
	let folder: PathBuf = left
		.components()
		.zip(right.components())
		.take_while(|(known, other)| known == other)
		.map(|(known, _)| known)
		.collect();
	(!folder.as_os_str().is_empty()).then_some(folder)
}
