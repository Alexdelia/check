use setting::{Preset, Stage, preset};
use toml::Table;

use super::command_line::{CommandLine, program_name};
use super::draft::Draft;
use super::hook_file::HookFile;
use super::known_hook::KnownHook;
use super::repository_view::RepositoryView;
use super::source_file::{SOURCE_NAME, SourceFile};
use super::source_hook::SourceHook;
use super::text_pattern::text_pattern_check;
use super::tool_translation::{note_wrapper, put_preset, put_valid, translate_tool};
use super::tool_use::ToolUse;
use super::treefmt::formatter_use_list;

const BARE_LIST_CAUSE: &str =
	"its hooks stand in a list without `repos:`, pre-commit itself reads that no more";
const DEFAULT_LARGE_KILOBYTE: i64 = 500;
const FOREIGN_LANGUAGE_LIST: [&str; 3] = ["docker", "docker_image", "fail"];
const LARGE_FILE: &str = "large-file";
const LARGE_FLAG: &str = "--maxkb=";
const MESSAGE_CAUSE: &str =
	"the preset commit-message judges the message, its key `pattern` holds the shape it must have";
const PATTERN_LANGUAGE: &str = "pygrep";
const REMOTE_CAUSE: &str = "what its `entry` is stands only in its repository: write a check with `command`, or with the preset pattern";
const RUNNABLE_LANGUAGE_LIST: [&str; 4] = ["script", "system", "unsupported", "unsupported_script"];
const TREEFMT: &str = "treefmt";
const UNKNOWN_CAUSE: &str =
	"no preset does its work and its command is not in this file: write a check with `command`";

pub(crate) fn translate_file(source: &SourceFile, view: &RepositoryView, draft: &mut Draft) {
	if let Some(pattern) = &source.file {
		draft.note(
			"files",
			format!("the pattern {pattern} for every hook is not kept"),
		);
	}
	if source.is_bare_list {
		draft.note(SOURCE_NAME, BARE_LIST_CAUSE);
	}
	for lost in &source.lost_list {
		draft.is_unread = true;
		draft.leave_out(
			lost.id.as_deref().unwrap_or(SOURCE_NAME),
			format!("not translated, {cause}", cause = lost.cause),
		);
	}
	for hook in &source.hook_list {
		let lost_count = draft.left_out_list.len();
		if let Err(cause) = translate_hook(hook, source, view, draft) {
			draft.leave_out(&hook.id, cause);
		}
		if draft.left_out_list.len() == lost_count && !hook.dependency_list.is_empty() {
			draft.need(&hook.id, &hook.dependency_list);
		}
	}
	drop_repeated_test(draft);
}

fn argument_list(hook: &SourceHook) -> Vec<String> {
	hook.argument_list.clone().unwrap_or_else(|| {
		KnownHook::find(&hook.id)
			.map_or(&[][..], |known| known.argument_list)
			.iter()
			.map(|&word| word.to_owned())
			.collect()
	})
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

fn entry(hook: &SourceHook) -> Result<&str, &'static str> {
	let language = hook.language.as_deref();
	let given = hook.entry.as_deref();
	let known = KnownHook::find(&hook.id);
	let is_known_language = hook.is_local || language.is_some() || known.is_some();
	if !is_known_language && given.is_some() {
		return Err(REMOTE_CAUSE);
	}
	if language.is_none_or(|name| RUNNABLE_LANGUAGE_LIST.contains(&name))
		&& let Some(entry) = given
	{
		return Ok(entry);
	}
	known
		.map(|found| found.entry)
		.or_else(|| {
			given.filter(|_| language.is_none_or(|name| !FOREIGN_LANGUAGE_LIST.contains(&name)))
		})
		.ok_or(UNKNOWN_CAUSE)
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
	let argument_list = argument_list(hook);
	let mut table = Table::new();
	let is_large_file = found.name == LARGE_FILE;
	if is_large_file {
		let kilobyte = argument_list
			.iter()
			.find_map(|word| word.strip_prefix(LARGE_FLAG)?.parse().ok())
			.unwrap_or(DEFAULT_LARGE_KILOBYTE);
		drop(table.insert("limit".to_owned(), kilobyte.saturating_mul(1024).into()));
	}
	if !is_large_file && !argument_list.is_empty() {
		draft.note(
			&hook.id,
			format!(
				"its arguments {given} are not kept",
				given = argument_list.join(" ")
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

fn translate_hook(
	hook: &SourceHook,
	source: &SourceFile,
	view: &RepositoryView,
	draft: &mut Draft,
) -> Result<(), String> {
	let file = HookFile::of(hook, source, view)?;
	let mut tool = ToolUse {
		exclude_list: file.exclude_list,
		file_list: file.file_list,
		is_by_type: file.is_by_type,
		script_list: file.script_list,
		stage: stage(hook)?,
		subject: hook.id.clone(),
		takes_file: hook.pass_filenames.unwrap_or(true),
		..ToolUse::default()
	};
	let language = hook.language.as_deref();
	if language == Some(PATTERN_LANGUAGE) {
		let check = text_pattern_check(hook, &tool)?;
		return put_valid(&tool, preset("pattern"), check, view, draft);
	}
	let entry = entry(hook)?;
	if let Some(policy) = preset(entry).filter(|found| found.program.is_none()) {
		return preset_hook(hook, policy, &tool, view, draft);
	}
	let line = CommandLine::read(entry, &argument_list(hook))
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
