use std::io;

use setting::{Check, FILE_KEY, OwnGlob};

use crate::literal_input::{ignored_value, literal_path};
use crate::survey::Survey;

const FOLDER_SIGN: char = '/';
const NEGATION: char = '!';
const SHOWN_COUNT: usize = 2;
const SHOWN_LENGTH: usize = 60;

pub(crate) fn idle_glob_list(check: &Check, survey: &Survey<'_>) -> io::Result<Vec<String>> {
	let mut warning_list = Vec::new();
	let mut name_list = Vec::new();
	let mut has_match = false;
	for glob in check
		.glob_list
		.iter()
		.filter(|glob| !is_only_taken(check, glob))
	{
		if matches_something(glob, survey)? {
			has_match |= is_chosen_file(glob);
			if glob.takes_no_folder {
				warning_list.push(idle_folder_warning(check, glob));
			}
		} else if is_file_name(glob) {
			name_list.push(glob);
		} else {
			warning_list.push(warning(check, glob, &[glob]));
		}
	}
	if let Some(first) = name_list.first().filter(|_| !has_match) {
		warning_list.insert(0, warning(check, first, &name_list));
	}
	Ok(warning_list)
}

fn idle_folder_warning(check: &Check, glob: &OwnGlob) -> String {
	format!(
		"{place}: check.{name}: '{pattern}' in '{key}' takes no judged folder away: take it out, leave the files out or allow their findings in the configuration of the tool or in the file itself",
		key = glob.key,
		name = check.name,
		pattern = shown_pattern(glob),
		place = glob.place
	)
}

fn is_chosen_file(glob: &OwnGlob) -> bool {
	glob.key == FILE_KEY && !is_regex(glob) && !glob.pattern.starts_with(NEGATION)
}

fn is_file_name(glob: &OwnGlob) -> bool {
	is_chosen_file(glob) && !glob.pattern.contains(FOLDER_SIGN)
}

fn is_only_taken(check: &Check, glob: &OwnGlob) -> bool {
	check.recorded && glob.pattern.starts_with(NEGATION)
}

const fn is_regex(glob: &OwnGlob) -> bool {
	!glob.rule.condition_list.is_empty()
}

fn matches_something(glob: &OwnGlob, survey: &Survey<'_>) -> io::Result<bool> {
	if survey.is_any_kept(&glob.rule) {
		return Ok(true);
	}
	if is_regex(glob) {
		return Ok(false);
	}
	literal_path(&glob.pattern).map_or(Ok(false), |path| {
		ignored_value(&path, survey).map(|value| value.is_some())
	})
}

fn shown_pattern(glob: &OwnGlob) -> String {
	match glob.pattern.char_indices().nth(SHOWN_LENGTH) {
		Some((end, _)) if is_regex(glob) => {
			format!(
				"{start}..",
				start = glob.pattern.get(..end).unwrap_or_default()
			)
		}
		_ => glob.pattern.clone(),
	}
}

fn warning(check: &Check, first: &OwnGlob, idle_list: &[&OwnGlob]) -> String {
	let shown_list: Vec<String> = idle_list
		.iter()
		.take(SHOWN_COUNT)
		.map(|glob| format!("'{pattern}'", pattern = shown_pattern(glob)))
		.collect();
	let rest = idle_list.len().saturating_sub(SHOWN_COUNT);
	let more = if rest == 0 {
		String::new()
	} else {
		format!(" and {rest} more")
	};
	let verb = if idle_list.len() == 1 {
		"matches"
	} else {
		"match"
	};
	format!(
		"{place}: check.{name}: {shown}{more} {verb} no file",
		name = check.name,
		place = first.place,
		shown = shown_list.join(", "),
	)
}
