use std::fs;
use std::path::Path;

use crate::HookEvent;
use crate::hook_file::starts_check;
use crate::legacy_file::runnable_legacy;

const PROGRAM_FOLDER: &str = "bin/";
const QUOTE_LIST: [char; 2] = ['"', '\''];

pub(crate) fn legacy_warning(directory: &Path, event: HookEvent) -> Option<String> {
	if !starts_check(&event.hook_path(directory)) {
		return None;
	}
	let legacy = runnable_legacy(directory, event)?;
	let content = fs::read(&legacy).ok()?;
	let text = String::from_utf8_lossy(&content);
	let cause_list: Vec<String> = HookEvent::list()
		.into_iter()
		.filter(|other| *other != event && calls(&text, *other))
		.filter(|other| loses_gate(directory, *other, &legacy))
		.map(|other| {
			format!(
				"calls the {name} hook, now a check hook that passes there without running {name}.legacy: call {name}.legacy instead",
				name = other.name()
			)
		})
		.chain(reads_own_name(&text).then(|| {
			"reads its own name, which now ends with .legacy: make sure it still does its work"
				.to_owned()
		}))
		.collect();
	(!cause_list.is_empty()).then(|| {
		format!(
			"{legacy} {cause_text}",
			legacy = legacy.display(),
			cause_text = cause_list.join(" and ")
		)
	})
}

fn calls(text: &str, event: HookEvent) -> bool {
	code_line_list(text).any(|line| {
		line.match_indices(event.name()).any(|(index, name)| {
			line.split_at_checked(index)
				.is_some_and(|(before, from_name)| {
					is_call(before) && from_name.strip_prefix(name).is_some_and(ends_word)
				})
		})
	})
}

fn code_line_list(text: &str) -> impl Iterator<Item = &str> {
	text.lines()
		.filter(|line| !line.trim_start().starts_with('#'))
}

fn ends_word(after: &str) -> bool {
	!after.starts_with(|next: char| next.is_alphanumeric() || ['-', '.', '_', '/'].contains(&next))
}

fn is_call(before: &str) -> bool {
	let path = before.trim_end_matches(QUOTE_LIST);
	(path.ends_with('/') && !path.ends_with(PROGRAM_FOLDER)) || before.contains("hook run ")
}

fn loses_gate(directory: &Path, event: HookEvent, caller: &Path) -> bool {
	starts_check(&event.hook_path(directory))
		&& runnable_legacy(directory, event).is_some_and(|legacy| legacy != caller)
}

fn reads_own_name(text: &str) -> bool {
	code_line_list(text)
		.any(|line| line.contains("${0##*/}") || (line.contains("basename") && line.contains("$0")))
}
