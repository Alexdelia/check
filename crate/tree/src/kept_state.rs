use std::path::Path;

use crate::Tree;

const BUILD_STATE: &str = "build/test_cache";
const PROJECT_FILE: &str = "pubspec.yaml";
const SPECIAL_LIST: [char; 6] = ['\\', '*', '?', '[', ']', '!'];
const STATE_LIST: [&str; 3] = [".dart_tool", ".mypy_cache", ".tox"];

pub(crate) fn kept_state_list(expected: &Tree) -> Vec<String> {
	let build_list = expected
		.iter()
		.filter(|(path, _)| path.file_name().is_some_and(|name| name == PROJECT_FILE))
		.filter_map(|(path, _)| path.parent().and_then(Path::to_str))
		.map(|folder| format!("/{place}", place = plain(&below(folder))));
	STATE_LIST
		.iter()
		.map(ToString::to_string)
		.chain(build_list)
		.collect()
}

fn below(folder: &str) -> String {
	if folder.is_empty() {
		BUILD_STATE.to_owned()
	} else {
		format!("{folder}/{BUILD_STATE}")
	}
}

fn plain(path: &str) -> String {
	path.chars()
		.flat_map(|letter| {
			SPECIAL_LIST
				.contains(&letter)
				.then_some('\\')
				.into_iter()
				.chain([letter])
		})
		.collect()
}
