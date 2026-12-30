use super::draft::{DraftCheck, check_name};
use super::source_hook::SourceHook;
use super::tool_use::ToolUse;

const IGNORE_CASE_LIST: [&str; 2] = ["--ignore-case", "-i"];
const MULTILINE: &str = "--multiline";
const MULTILINE_CAUSE: &str = "its argument --multiline matches over several lines, the preset pattern judges each line alone";

pub(super) fn text_pattern_check(hook: &SourceHook, tool: &ToolUse) -> Result<DraftCheck, String> {
	let pattern = hook
		.entry
		.as_deref()
		.filter(|pattern| !pattern.is_empty())
		.ok_or("its `entry` holds no pattern")?;
	let mut ignores_case = false;
	for word in hook.argument_list.iter().flatten() {
		if word == MULTILINE {
			return Err(MULTILINE_CAUSE.to_owned());
		}
		if !IGNORE_CASE_LIST.contains(&word.as_str()) {
			return Err(format!(
				"its argument {word} has no place in the preset pattern"
			));
		}
		ignores_case = true;
	}
	let flag = match (ignores_case, holds_byte(pattern)) {
		(false, false) => "",
		(false, true) => "(?-u)",
		(true, false) => "(?i)",
		(true, true) => "(?i-u)",
	};
	let mut check = DraftCheck::of(&check_name(&hook.id))
		.with("preset", "pattern")
		.with("pattern", format!("{flag}{pattern}"));
	if !tool.file_list.is_empty() {
		check.set("file", tool.file_list.clone());
	}
	if !tool.exclude_list.is_empty() {
		check.set("exclude", tool.exclude_list.clone());
	}
	Ok(check)
}

fn holds_byte(pattern: &str) -> bool {
	let mut letter_iter = pattern.chars();
	while let Some(letter) = letter_iter.next() {
		if letter == '\\'
			&& letter_iter.next() == Some('x')
			&& letter_iter
				.next()
				.is_some_and(|digit| matches!(digit, '8' | '9' | 'a'..='f' | 'A'..='F'))
		{
			return true;
		}
	}
	false
}
