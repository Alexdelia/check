use std::collections::BTreeSet;
use std::iter;
use std::path::Path;

use setting::Check;
use toml::Value;

const INPUT_KEY: &str = "input";
const NOTHING: &str = "!**";
const SHOWN_COUNT: usize = 5;
const SIGN_LIST: [char; 8] = ['!', '*', '?', '[', '\\', ']', '{', '}'];

pub(crate) fn way_out<'path>(
	check: &Check,
	read_list: impl Iterator<Item = &'path Path>,
) -> Option<String> {
	let given_list: Vec<&str> = check
		.glob_list
		.iter()
		.filter(|glob| glob.key == INPUT_KEY)
		.map(|glob| glob.pattern.as_str())
		.collect();
	if given_list.contains(&NOTHING) {
		return None;
	}
	let path_list: Vec<&Path> = read_list.filter(|path| path.is_relative()).collect();
	let wanted_set = name_set(&path_list).or_else(|| folder_set(&path_list))?;
	let pattern_list: Vec<String> = iter::once(NOTHING)
		.chain(wanted_set.iter().map(String::as_str))
		.chain(given_list)
		.map(|pattern| Value::from(pattern).to_string())
		.collect();
	Some(format!(
		"{INPUT_KEY} = [{list}] counts only what it read",
		list = pattern_list.join(", ")
	))
}

fn folder_set(path_list: &[&Path]) -> Option<BTreeSet<String>> {
	let parent_set: BTreeSet<&Path> = path_list.iter().filter_map(|path| path.parent()).collect();
	let is_root = |folder: &Path| folder.as_os_str().is_empty();
	let highest = |folder: &Path| {
		!is_root(folder)
			&& !folder
				.ancestors()
				.skip(1)
				.any(|above| !is_root(above) && parent_set.contains(above))
	};
	let name_iter = path_list
		.iter()
		.filter(|path| path.parent().is_some_and(is_root))
		.map(|path| plain_text(path));
	let folder_iter = parent_set
		.iter()
		.filter(|folder| highest(folder))
		.map(|folder| plain_text(folder).map(|text| format!("{text}/")));
	few(name_iter.chain(folder_iter))
}

fn few(text_iter: impl Iterator<Item = Option<String>>) -> Option<BTreeSet<String>> {
	let mut text_set = BTreeSet::new();
	for text in text_iter {
		let _: bool = text_set.insert(text?);
		if text_set.len() > SHOWN_COUNT {
			return None;
		}
	}
	(!text_set.is_empty()).then_some(text_set)
}

fn name_set(path_list: &[&Path]) -> Option<BTreeSet<String>> {
	few(path_list.iter().map(|path| {
		path.file_name()
			.and_then(|name| plain_text(Path::new(name)))
	}))
}

fn plain_text(path: &Path) -> Option<String> {
	path.to_str()
		.filter(|text| !text.contains(SIGN_LIST) && !text.contains(char::is_control))
		.map(str::to_owned)
}
