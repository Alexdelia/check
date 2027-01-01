use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use setting::{Check, Kind};

const ADDED_OPTION_KEY: &str = "addopts";
const ADDED_OPTION_VARIABLE: &str = "PYTEST_ADDOPTS";
const BATS: &str = "bats";
const BATS_OPTION: &str = "--filter-status";
const CONFIG_LIST: [&str; 7] = [
	".pytest.ini",
	".pytest.toml",
	"pyproject.toml",
	"pytest.ini",
	"pytest.toml",
	"setup.cfg",
	"tox.ini",
];
const PYTEST_LIST: [&str; 2] = ["py.test", "pytest"];
const PYTEST_OPTION_LIST: [&str; 4] = ["--last-failed", "--lf", "--stepwise", "--sw"];
const QUOTE_LIST: [char; 6] = ['"', '\'', ',', '[', ']', '='];

pub fn remembered_choice<ConfigList>(
	word_list: &[String],
	variable_map: &BTreeMap<String, String>,
	config_list: ConfigList,
) -> Option<String>
where
	ConfigList: Iterator<Item = String>,
{
	let own_list: Vec<&str> = word_list
		.iter()
		.flat_map(|word| option_list(word))
		.collect();
	let starts = |name: &str| {
		own_list
			.iter()
			.any(|word| Path::new(word).file_name().is_some_and(|file| file == name))
	};
	if starts(BATS) && own_list.contains(&BATS_OPTION) {
		return Some(BATS_OPTION.to_owned());
	}
	if !PYTEST_LIST.iter().any(|name| starts(name)) {
		return None;
	}
	let chosen = |text: &str| {
		option_list(text)
			.find(|word| PYTEST_OPTION_LIST.contains(word))
			.map(str::to_owned)
	};
	word_list
		.iter()
		.find_map(|word| chosen(word))
		.or_else(|| chosen(variable_map.get(ADDED_OPTION_VARIABLE)?))
		.or_else(|| {
			config_list
				.map(|config| added_option(&config))
				.find_map(|text| chosen(&text))
		})
}

pub(crate) fn config_path_list(check: &Check) -> Vec<PathBuf> {
	check
		.directory
		.ancestors()
		.flat_map(|folder| CONFIG_LIST.iter().map(|name| folder.join(name)))
		.collect()
}

pub(crate) fn started_word_list(check: &Check) -> &[String] {
	match &check.kind {
		Kind::Command(command) => &command.argv,
		Kind::Format(_) | Kind::Policy(_) | Kind::Test(_) => &[],
	}
}

fn added_option(config: &str) -> String {
	let mut is_inside = false;
	let mut found = String::new();
	for line in config.lines() {
		let is_continued = line.starts_with(char::is_whitespace)
			|| line.trim_start().starts_with([']', '"', '\'']);
		if !is_continued && !line.trim().is_empty() {
			is_inside = line.starts_with(ADDED_OPTION_KEY);
		}
		if is_inside {
			found.push_str(line);
			found.push('\n');
		}
	}
	found
}

fn option_list(text: &str) -> impl Iterator<Item = &str> {
	text.split(|letter: char| letter.is_whitespace() || QUOTE_LIST.contains(&letter))
		.filter(|word| !word.is_empty())
}
