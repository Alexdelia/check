use crate::glob_alternative::alternative_list;
use crate::glob_scan::GlobScan;
use crate::pattern::is_negated;

const EVERYWHERE: &str = "**";
const SEPARATOR: char = '/';

pub(crate) fn script_glob_list(name_list: &[String]) -> Result<Vec<String>, String> {
	let mut found = Vec::new();
	for name in name_list.iter().filter(|text| !is_negated(text)) {
		found.extend(
			alternative_list(name)?
				.iter()
				.filter_map(|text| folder_glob(text)),
		);
	}
	Ok(found)
}

fn folder_glob(text: &str) -> Option<String> {
	let part_list: Vec<&str> = text
		.split(SEPARATOR)
		.filter(|part| !part.is_empty())
		.collect();
	let first_wildcard = part_list
		.iter()
		.position(|part| GlobScan::of(part).holds_wildcard())?;
	let folder_list = part_list.get(..first_wildcard)?;
	if folder_list.is_empty() {
		return Some(EVERYWHERE.to_owned());
	}
	Some(format!("/{folder}/", folder = folder_list.join("/")))
}
