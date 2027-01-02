use std::collections::BTreeMap;
use std::path::Path;

use toml::{Table, Value};

use crate::argument_file::with_argument_file;

const ADDED_OPTION_KEY: &str = "addopts";
pub(crate) const ADDED_OPTION_VARIABLE: &str = "PYTEST_ADDOPTS";
const BATS: &str = "bats";
const BATS_OPTION: &str = "--filter-status";
const COMMENT_LIST: [char; 2] = ['#', ';'];
pub(crate) const CONFIG_LIST: [&str; 7] = [
	".pytest.ini",
	".pytest.toml",
	"pyproject.toml",
	"pytest.ini",
	"pytest.toml",
	"setup.cfg",
	"tox.ini",
];
const CONTINUED_LIST: [char; 4] = ['"', '\'', '-', ']'];
pub(crate) const PYTEST_LIST: [&str; 2] = ["py.test", "pytest"];
const PYTEST_OPTION_LIST: [&str; 6] = [
	"--last-failed",
	"--lf",
	"--stepwise",
	"--stepwise-skip",
	"--sw",
	"--sw-skip",
];
const QUOTE_LIST: [char; 6] = ['"', '\'', ',', '[', ']', '='];

pub fn remembered_choice<ConfigList>(
	word_list: &[String],
	variable_map: &BTreeMap<String, String>,
	mut config_list: ConfigList,
	read: &dyn Fn(&str) -> Option<String>,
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
	word_list
		.iter()
		.find_map(|word| chosen(word, read))
		.or_else(|| chosen(variable_map.get(ADDED_OPTION_VARIABLE)?, read))
		.or_else(|| config_list.find_map(|config| chosen_in_config(&config, read)))
}

fn added_option(config: &str) -> String {
	config.parse::<Table>().map_or_else(
		|_| added_option_by_line(config),
		|table| added_option_of(&table).join("\n"),
	)
}

fn added_option_by_line(config: &str) -> String {
	let mut is_inside = false;
	let mut found = String::new();
	for line in config.lines() {
		let text = line.trim_start();
		if text.is_empty() || text.starts_with(COMMENT_LIST) {
			continue;
		}
		let is_continued =
			line.starts_with(char::is_whitespace) || text.starts_with(CONTINUED_LIST);
		is_inside = text.contains(ADDED_OPTION_KEY) || (is_inside && is_continued);
		if is_inside {
			found.push_str(line);
			found.push('\n');
		}
	}
	found
}

fn added_option_of(table: &Table) -> Vec<String> {
	table
		.iter()
		.flat_map(|(key, value)| match value {
			Value::Table(inner) => added_option_of(inner),
			_ if key != ADDED_OPTION_KEY => Vec::new(),
			Value::Array(word_list) => word_list
				.iter()
				.filter_map(Value::as_str)
				.map(str::to_owned)
				.collect(),
			Value::String(text) => vec![text.clone()],
			Value::Boolean(_) | Value::Datetime(_) | Value::Float(_) | Value::Integer(_) => {
				Vec::new()
			}
		})
		.collect()
}

fn chosen(text: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
	with_argument_file(text, read).iter().find_map(|found| {
		option_list(found)
			.find(|word| PYTEST_OPTION_LIST.contains(word))
			.map(str::to_owned)
	})
}

pub(crate) fn chosen_in_config(
	config: &str,
	read: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
	chosen(&added_option(config), read)
}

pub(crate) fn option_list(text: &str) -> impl Iterator<Item = &str> {
	text.split(|letter: char| letter.is_whitespace() || QUOTE_LIST.contains(&letter))
		.filter(|word| !word.is_empty())
}
