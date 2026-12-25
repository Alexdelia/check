use std::collections::{BTreeMap, BTreeSet};

use crate::decided_variable::verify_variable;
use crate::entry::Entry;
use crate::pattern::is_negated;
use crate::repo_path::repo_path;
use crate::{CacheRule, SettingError, Stage};

const CACHE_TYPE: &str = "true, false or a duration such as '24h'";
const EXIT_LIMIT: i64 = 255;
const NOT_PLAIN_LIST: [char; 7] = ['*', '?', '[', '\\', ']', '{', '}'];
const STAGE_LIST: [(&str, Stage); 4] = [
	("commit", Stage::Commit),
	("push", Stage::Push),
	("manual", Stage::Manual),
	("message", Stage::Message),
];

pub(crate) fn cache(entry: &Entry<'_>) -> Result<CacheRule, SettingError> {
	let value = entry.value.get_ref();
	match value.as_bool() {
		Some(true) => Ok(CacheRule::Content),
		Some(false) => Ok(CacheRule::Never),
		None if value.is_str() => entry.duration().map(CacheRule::For),
		None => Err(entry.expected(CACHE_TYPE)),
	}
}

pub(crate) fn command(entry: &Entry<'_>) -> Result<Vec<String>, SettingError> {
	let argv = entry.filled_string_list()?;
	if argv
		.first()
		.is_some_and(|program| program.trim().is_empty())
	{
		return Err(entry.error(format!(
			"key '{key}' starts with an empty program name",
			key = entry.key
		)));
	}
	Ok(argv)
}

pub(crate) fn env_map(
	entry_map: &BTreeMap<&str, Entry<'_>>,
) -> Result<BTreeMap<String, String>, SettingError> {
	entry_map
		.values()
		.map(|entry| {
			if entry.key.is_empty() || entry.key.contains(['=', '\0']) {
				return Err(entry.key_error(format!(
					"'{key}' cannot be the name of a variable",
					key = entry.key.escape_debug()
				)));
			}
			verify_variable(entry)?;
			Ok((entry.key.to_owned(), entry.string()?))
		})
		.collect()
}

pub(crate) fn exit_list(entry: &Entry<'_>) -> Result<Vec<i32>, SettingError> {
	let exit_set: BTreeSet<i32> = entry
		.element_list("a list of exit codes")?
		.iter()
		.map(|element| {
			let code = element.integer()?;
			i32::try_from(code)
				.ok()
				.filter(|_| (0..=EXIT_LIMIT).contains(&code))
				.ok_or_else(|| {
					element.error(format!(
						"exit code {code} is not between 0 and {EXIT_LIMIT}"
					))
				})
		})
		.collect::<Result<_, _>>()?;
	if exit_set.is_empty() {
		return Err(entry.error(format!("key '{key}' must not be empty", key = entry.key)));
	}
	Ok(exit_set.into_iter().collect())
}

pub(crate) fn extra_glob_list(entry: &Entry<'_>) -> Result<Vec<String>, SettingError> {
	let pattern_list = entry.glob_list()?;
	if only_negated(&pattern_list) {
		return Err(only_negated_error(entry));
	}
	Ok(pattern_list)
}

pub(crate) fn glob_list(entry: &Entry<'_>) -> Result<Vec<String>, SettingError> {
	let pattern_list = extra_glob_list(entry)?;
	if pattern_list.is_empty() {
		return Err(entry
			.error(format!("key '{key}' must not be empty", key = entry.key))
			.with_help("write '**' for every file"));
	}
	Ok(pattern_list)
}

pub(crate) fn marker(entry: &Entry<'_>) -> Result<String, SettingError> {
	let name = entry.text()?;
	let path = repo_path(&name)
		.ok()
		.filter(|path| !name.contains(NOT_PLAIN_LIST) && !path.as_os_str().is_empty())
		.and_then(|path| path.to_str().map(str::to_owned));
	path.ok_or_else(|| {
		entry
			.error(format!(
				"marker '{name}' must be the name of a file or its path below the folder it marks"
			))
			.with_help(
				"for example marker = \"package.json\" or marker = \"nix/default.nix\", no pattern",
			)
	})
}

pub(crate) fn name_list(entry: &Entry<'_>) -> Result<Vec<String>, SettingError> {
	let mut seen = BTreeSet::new();
	entry
		.element_list("a list of names")?
		.iter()
		.map(|element| {
			let name = element.text()?;
			if !seen.insert(name.clone()) {
				return Err(element.error(format!("'{name}' is given twice")));
			}
			Ok(name)
		})
		.collect()
}

pub(crate) fn only_negated(pattern_list: &[String]) -> bool {
	!pattern_list.is_empty() && pattern_list.iter().all(|text| is_negated(text))
}

pub(crate) fn only_negated_error(entry: &Entry<'_>) -> SettingError {
	entry
		.error(format!(
			"key '{key}' only holds patterns starting with '!', which take away from the others",
			key = entry.key
		))
		.with_help("add the pattern they take away from, '**' for every file")
}

pub(crate) fn pass_env_list(entry: &Entry<'_>) -> Result<Vec<String>, SettingError> {
	entry
		.element_list("a list of variable names")?
		.iter()
		.map(|element| {
			let name = element.text()?;
			if name.contains(|letter: char| letter == '=' || letter.is_whitespace()) {
				return Err(element
					.error(format!("'{name}' cannot be the name of a variable"))
					.with_help("give names only, such as 'HOME' or 'DEMO_*', values go in 'env'"));
			}
			Ok(name)
		})
		.collect()
}

pub(crate) fn slot(entry: &Entry<'_>) -> Result<u32, SettingError> {
	u32::try_from(entry.integer()?)
		.ok()
		.filter(|&count| count > 0)
		.ok_or_else(|| entry.error("key 'slot' must be 1 or more"))
}

pub(crate) fn stage(entry: &Entry<'_>) -> Result<Stage, SettingError> {
	let name = entry.string()?;
	STAGE_LIST
		.iter()
		.find(|&&(known, _)| known == name)
		.map(|&(_, stage)| stage)
		.ok_or_else(|| {
			entry
				.error(format!("unknown stage '{name}'"))
				.with_help("stages: commit, push, manual, message")
		})
}

pub(crate) fn variant_list(entry: &Entry<'_>) -> Result<Vec<Vec<String>>, SettingError> {
	let variant_list: Vec<Vec<String>> = entry
		.element_list("a list of lists of arguments")?
		.iter()
		.map(|element| {
			if !element.value.get_ref().is_array() {
				return Err(element
					.error("each 'variant' must be a list of arguments")
					.with_help(
						"for example variant = [[\"--all-features\"], [\"--no-default-features\"]]",
					));
			}
			element.string_list()
		})
		.collect::<Result<_, _>>()?;
	if variant_list.is_empty() {
		return Err(entry.error("key 'variant' must not be empty"));
	}
	Ok(variant_list)
}
