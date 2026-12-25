use std::ffi::OsString;

use setting::ROOT_PLACEHOLDER;

use crate::Place;

pub(crate) const TEMPORARY_PLACEHOLDER: &str = "{tmp}";

pub(crate) fn filled(text: &str, place: &Place<'_>) -> OsString {
	let folder_list = [
		(ROOT_PLACEHOLDER, place.root),
		(TEMPORARY_PLACEHOLDER, place.temporary),
	];
	let mut result = OsString::new();
	let mut rest = text;
	while let Some((before, folder, after)) = folder_list
		.iter()
		.filter_map(|&(placeholder, folder)| {
			let (before, after) = rest.split_once(placeholder)?;
			Some((before, folder, after))
		})
		.min_by_key(|(before, ..)| before.len())
	{
		result.push(before);
		result.push(folder);
		rest = after;
	}
	result.push(rest);
	result
}
