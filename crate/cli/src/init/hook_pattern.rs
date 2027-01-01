use setting::PathRegex;
use yaml::Yaml;

use super::source_file::SourceFile;
use super::source_hook::SourceHook;
use super::yaml_key::value_of;

const EVERY_PATH: &str = "";
const NO_PATH_LIST: [&str; 2] = ["$^", "^$"];

pub(super) fn exclusion(regex: Option<&PathRegex>) -> Option<&PathRegex> {
	regex.filter(|found| !finds_nothing(found))
}

pub(super) fn narrowing(regex: Option<&PathRegex>) -> Option<&PathRegex> {
	regex.filter(|found| !finds_all(found))
}

pub(super) fn off_switch(hook: &SourceHook, source: &SourceFile) -> Option<String> {
	let file = [&hook.file, &source.file]
		.into_iter()
		.flatten()
		.find(|regex| finds_nothing(regex))
		.map(|regex| format!("files: {text}", text = regex.text()));
	file.or_else(|| {
		[&hook.exclude, &source.exclude]
			.into_iter()
			.flatten()
			.any(finds_all)
			.then(|| "exclude: ''".to_owned())
	})
}

pub(super) fn pattern_of(map: &Yaml, name: &str) -> Result<Option<PathRegex>, String> {
	value_of::<String>(map, name)?
		.map(|pattern| {
			PathRegex::read(&pattern).map_err(|cause| {
				let line = map.get(name).map_or(map.line, |place| place.line);
				format!("line {line}: `{name}`: the regex {cause}")
			})
		})
		.transpose()
}

fn finds_all(regex: &PathRegex) -> bool {
	regex.text() == EVERY_PATH
}

fn finds_nothing(regex: &PathRegex) -> bool {
	NO_PATH_LIST.contains(&regex.text())
}
