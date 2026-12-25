use std::collections::BTreeSet;

use setting::{Preset, Stage, preset};
use toml::Table;

use super::command_line::{CommandLine, program_name};
use super::draft::{Draft, DraftCheck, check_name};
use super::file_pattern::glob_list;
use super::file_tag::tag_glob_list;
use super::known_hook::known_entry;
use super::repository_view::RepositoryView;
use super::source_hook::{SourceFile, SourceHook};
use super::tool_translation::{note_wrapper, put_preset, put_valid, translate_tool};
use super::tool_use::ToolUse;
use super::treefmt::formatter_use_list;

const DEFAULT_LARGE_KILOBYTE: i64 = 500;
const LARGE_FILE: &str = "large-file";
const LARGE_FLAG: &str = "--maxkb=";
const MESSAGE_CAUSE: &str =
	"the preset commit-message judges the message, its key `pattern` holds the shape it must have";
const PATTERN_LANGUAGE: &str = "pygrep";
const RUNNABLE_LANGUAGE_LIST: [&str; 4] = ["script", "system", "unsupported", "unsupported_script"];
const TREEFMT: &str = "treefmt";

pub(crate) fn translate_file(source: &SourceFile, view: &RepositoryView, draft: &mut Draft) {
	if let Some(pattern) = &source.file {
		draft.note(
			"files",
			format!("the pattern {pattern} for every hook is not kept"),
		);
	}
	for hook in &source.hook_list {
		if let Err(cause) = translate_hook(hook, source, view, draft) {
			draft.note(&hook.id, format!("left out, {cause}"));
		}
	}
	drop_repeated_test(draft);
}

fn drop_repeated_test(draft: &mut Draft) {
	let runs = |name: &str| {
		draft
			.check_list
			.iter()
			.any(|check| check.name == name && check.is_translated)
	};
	if runs("coverage") && !runs("test") {
		draft.remove("test");
	}
}

fn exclude_list(hook: &SourceHook, source: &SourceFile) -> Result<Vec<String>, String> {
	let mut found: Vec<String> = Vec::new();
	for pattern in [&source.exclude, &hook.exclude].into_iter().flatten() {
		found.extend(glob_list(pattern).ok_or_else(|| unread(pattern))?);
	}
	found.extend(tagged(&[], &hook.excluded_type_list)?);
	let mut seen_set = BTreeSet::new();
	found.retain(|glob| seen_set.insert(glob.clone()));
	Ok(found)
}

fn file_list(hook: &SourceHook) -> Result<Vec<String>, String> {
	let tagged = tagged(&hook.type_list, &hook.type_or_list)?;
	let Some(pattern) = &hook.file else {
		return Ok(tagged);
	};
	let named = glob_list(pattern).ok_or_else(|| unread(pattern))?;
	let is_inside = |glob: &String| {
		tagged
			.iter()
			.any(|tag| glob.ends_with(tag.trim_start_matches('*')))
	};
	if tagged.is_empty() || named.iter().all(is_inside) {
		return Ok(named);
	}
	named
		.iter()
		.map(|glob| glob.strip_suffix("/**"))
		.collect::<Option<Vec<_>>>()
		.map(|folder_list| {
			folder_list
				.iter()
				.flat_map(|folder| tagged.iter().map(move |tag| format!("{folder}/**/{tag}")))
				.collect()
		})
		.ok_or_else(|| format!("its pattern {pattern} and its file type do not fit in 1 list"))
}

fn is_treefmt_first(tool: &ToolUse) -> bool {
	tool.word_list
		.first()
		.is_some_and(|word| program_name(word) == TREEFMT)
}

fn preset_hook(
	hook: &SourceHook,
	found: &Preset,
	tool: &ToolUse,
	view: &RepositoryView,
	draft: &mut Draft,
) -> Result<(), String> {
	let mut table = Table::new();
	let is_large_file = found.name == LARGE_FILE;
	if is_large_file {
		let kilobyte = hook
			.argument_list
			.iter()
			.find_map(|word| word.strip_prefix(LARGE_FLAG)?.parse().ok())
			.unwrap_or(DEFAULT_LARGE_KILOBYTE);
		drop(table.insert("limit".to_owned(), kilobyte.saturating_mul(1024).into()));
	}
	if !is_large_file && !hook.argument_list.is_empty() {
		draft.note(
			&hook.id,
			format!(
				"its arguments {given} are not kept",
				given = hook.argument_list.join(" ")
			),
		);
	}
	put_preset(tool, found, table, view, draft)
}

fn stage(hook: &SourceHook) -> Result<Option<Stage>, String> {
	let list = &hook.stage_list;
	let holds = |name_list: &[&str]| list.iter().any(|given| name_list.contains(&given.as_str()));
	if list.is_empty() || holds(&["commit", "pre-commit", "pre-merge-commit"]) {
		return Ok(Some(Stage::Commit));
	}
	if holds(&["pre-push", "push"]) {
		return Ok(Some(Stage::Push));
	}
	if holds(&["manual"]) {
		return Ok(Some(Stage::Manual));
	}
	if holds(&["commit-msg"]) {
		return Err(MESSAGE_CAUSE.to_owned());
	}
	Err(format!(
		"it runs at {given}, check has no such stage",
		given = list.join(", ")
	))
}

fn tagged(every_list: &[String], either_list: &[String]) -> Result<Vec<String>, String> {
	tag_glob_list(every_list, either_list)
		.map_err(|tag| format!("its file type {name} has no pattern", name = tag.0))
}

fn text_pattern_check(hook: &SourceHook, tool: &ToolUse) -> DraftCheck {
	let mut check = DraftCheck::of(&check_name(&hook.id))
		.with("preset", "pattern")
		.with("pattern", hook.entry.clone().unwrap_or_default());
	if !tool.file_list.is_empty() {
		check.set("file", tool.file_list.clone());
	}
	if !tool.exclude_list.is_empty() {
		check.set("exclude", tool.exclude_list.clone());
	}
	check
}

fn translate_hook(
	hook: &SourceHook,
	source: &SourceFile,
	view: &RepositoryView,
	draft: &mut Draft,
) -> Result<(), String> {
	let mut tool = ToolUse {
		exclude_list: exclude_list(hook, source)?,
		stage: stage(hook)?,
		subject: hook.id.clone(),
		takes_file: hook.pass_filenames.unwrap_or(true),
		..ToolUse::default()
	};
	let language = hook.language.as_deref();
	if language == Some(PATTERN_LANGUAGE) {
		tool.file_list = file_list(hook)?;
		let check = text_pattern_check(hook, &tool);
		return put_valid(&tool, preset("pattern"), check, view, draft);
	}
	let is_runnable = language.is_some_and(|name| RUNNABLE_LANGUAGE_LIST.contains(&name));
	let entry = match hook.entry.as_deref().filter(|_| is_runnable) {
		Some(entry) => entry,
		None => {
			known_entry(&hook.id).ok_or("no preset does its work, write a check with `command`")?
		}
	};
	tool.file_list = file_list(hook)?;
	if let Some(policy) = preset(entry).filter(|found| found.program.is_none()) {
		return preset_hook(hook, policy, &tool, view, draft);
	}
	let line = CommandLine::read(entry, &hook.argument_list)
		.filter(|line| !line.word_list.is_empty())
		.ok_or("its command line is not understood")?;
	tool.env_list = line.env_list;
	tool.word_list = line.word_list;
	match formatter_use_list(&tool, view) {
		Some(found) => {
			let formatter_list = found?;
			note_wrapper(&tool, usize::from(!is_treefmt_first(&tool)), draft);
			for formatter in formatter_list {
				translate_tool(&formatter, view, draft);
			}
		}
		None => translate_tool(&tool, view, draft),
	}
	Ok(())
}

fn unread(pattern: &str) -> String {
	format!("its pattern {pattern} is not understood, write the globs by hand")
}
