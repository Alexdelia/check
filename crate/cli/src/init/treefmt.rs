use std::fs;
use std::path::Path;

use serde::Deserialize;
use setting::FileRule;
use toml::Table;
use toml::de::Error as ParseError;

use super::command_line::{is_store_path, program_name};
use super::repository_view::RepositoryView;
use super::tool_use::{ToolOrigin, ToolUse};

const CONFIG_FLAG: &str = "--config-file";
const DEFAULT_EXCLUDE_LIST: [&str; 10] = [
	"*.lock",
	"*.patch",
	".gitignore",
	".gitmodules",
	".hgignore",
	".svnignore",
	"LICENSE",
	"go.mod",
	"go.sum",
	"package-lock.json",
];
const PROGRAM: &str = "treefmt";
const TRACKED_CONFIG_LIST: [&str; 2] = ["treefmt.toml", ".treefmt.toml"];

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Config {
	#[serde(rename = "excludes")]
	exclude_list: Vec<String>,
	formatter: Table,
	global: Global,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Formatter {
	command: String,
	#[serde(rename = "excludes")]
	exclude_list: Vec<String>,
	#[serde(rename = "includes")]
	include_list: Vec<String>,
	#[serde(rename = "options")]
	option_list: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Global {
	#[serde(rename = "excludes")]
	exclude_list: Vec<String>,
}

pub(crate) fn formatter_use_list(
	tool: &ToolUse,
	view: &RepositoryView,
) -> Option<Result<Vec<ToolUse>, String>> {
	let position = tool
		.word_list
		.iter()
		.position(|word| program_name(word) == PROGRAM)?;
	let word_list = tool.word_list.get(position..)?;
	Some(config_text(word_list, view).and_then(|text| {
		let config: Config = toml::from_str(&text)
			.map_err(|error| format!("its config: {cause}", cause = error.message()))?;
		read(tool, config, view)
	}))
}

fn config_flag(text: &str) -> Option<String> {
	let after = text.split_once(CONFIG_FLAG)?.1;
	after
		.trim_start_matches(['=', ' '])
		.split_whitespace()
		.next()
		.map(|word| word.trim_matches(['"', '\'']).to_owned())
}

fn config_text(word_list: &[String], view: &RepositoryView) -> Result<String, String> {
	let named = config_flag(&word_list.join(" ")).or_else(|| {
		let program = word_list.first().filter(|word| is_store_path(word))?;
		config_flag(&fs::read_to_string(program).ok()?)
	});
	let missing = || "its list of formatters is not found".to_owned();
	named
		.map_or_else(
			|| {
				TRACKED_CONFIG_LIST
					.iter()
					.find_map(|name| view.text(Path::new(name)))
			},
			|path| fs::read_to_string(view.root.join(path)).ok(),
		)
		.ok_or_else(missing)
}

fn glob(given: &str) -> Result<String, String> {
	let Some((folder, name)) = given.rsplit_once('/') else {
		return Ok(given.to_owned());
	};
	if folder.contains('*') && !folder.ends_with("**") {
		return Err(format!("its pattern {given} is not understood"));
	}
	Ok(match name {
		"*" => format!("{folder}/**"),
		"" | "**" => given.to_owned(),
		_ if name.contains('*') && !folder.ends_with("**") => format!("{folder}/**/{name}"),
		_ if folder.is_empty() || given.starts_with("**/") => given.to_owned(),
		_ => format!("/{given}"),
	})
}

fn is_disjoint(exclude: &str, include_list: &[String]) -> bool {
	let is_plain = |text: &str| !text.contains(['/', '?', '[', '{']);
	let name = exclude.trim_start_matches('*');
	is_plain(exclude)
		&& !name.contains('*')
		&& include_list.iter().all(|include| {
			let suffix = include.strip_prefix('*').unwrap_or_default();
			suffix.starts_with('.')
				&& is_plain(suffix)
				&& !suffix.contains('*')
				&& !name.ends_with(suffix)
				&& !(exclude.starts_with('*') && suffix.ends_with(name))
		})
}

fn matters(exclude: &str, include_list: &[String], view: &RepositoryView) -> bool {
	if is_disjoint(exclude, include_list) {
		return false;
	}
	if !DEFAULT_EXCLUDE_LIST.contains(&exclude) {
		return true;
	}
	let excluded = FileRule::new(&[exclude.to_owned()], &[]).unwrap_or_default();
	let included = FileRule::new(include_list, &[]).unwrap_or_default();
	view.path_list
		.iter()
		.any(|path| excluded.selects(path) && included.selects(path))
}

fn read(tool: &ToolUse, config: Config, view: &RepositoryView) -> Result<Vec<ToolUse>, String> {
	let shared_list = [config.exclude_list, config.global.exclude_list].concat();
	config
		.formatter
		.into_iter()
		.map(|(name, value)| {
			let formatter: Formatter = value
				.try_into()
				.map_err(|error: ParseError| format!("{name}: {error}"))?;
			let include_list = formatter
				.include_list
				.iter()
				.map(|given| glob(given))
				.collect::<Result<Vec<_>, _>>()?;
			let exclude_list = shared_list
				.iter()
				.chain(&formatter.exclude_list)
				.filter(|exclude| matters(exclude, &include_list, view))
				.map(|given| glob(given))
				.chain(tool.exclude_list.iter().cloned().map(Ok))
				.collect::<Result<Vec<_>, _>>()?;
			Ok(ToolUse {
				condition_list: tool.condition_list.clone(),
				env_list: tool.env_list.clone(),
				exclude_list,
				exclude_regex_list: tool.exclude_regex_list.clone(),
				file_list: include_list,
				given_list: Vec::new(),
				later_list: Vec::new(),
				rewrites: true,
				script_list: Vec::new(),
				stage: tool.stage,
				subject: name,
				origin: ToolOrigin::Formatter,
				takes_file: true,
				word_list: [vec![formatter.command], formatter.option_list].concat(),
			})
		})
		.collect()
}
