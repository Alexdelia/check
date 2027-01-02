use std::path::{Path, PathBuf};

use setting::{Check, FILE_KEY, FileRule, Preset, Project, UnitRule};

use super::draft::{Draft, DraftCheck};
use super::repository_view::RepositoryView;
use super::tool_use::ToolUse;

const CANNOT_JUDGE: &str = "pre-commit gives it files that its preset cannot judge";
const JUDGES_WHEN_NAMED: &str =
	"pre-commit gives it files that its preset judges only when `file` names them";
const LEAVES_OUT: &str = "its preset leaves out by itself";
const SHOWN_COUNT: usize = 5;

pub(super) fn note_unjudged(
	tool: &ToolUse,
	found: Option<&Preset>,
	written: &DraftCheck,
	project: &Project,
	view: &RepositoryView,
	draft: &mut Draft,
) {
	let check_list: Vec<&Check> = project
		.check_list
		.iter()
		.filter(|check| check.unit == UnitRule::File)
		.collect();
	if check_list.is_empty() {
		return;
	}
	let script_list: Vec<&PathBuf> = tool
		.script_list
		.iter()
		.filter(|path| !check_list.iter().any(|check| judges(check, path, view)))
		.collect();
	if !script_list.is_empty() {
		let advice = if written.table.contains_key(FILE_KEY) {
			", add them to its `file`"
		} else {
			""
		};
		draft.note(
			&tool.subject,
			format!(
				"scripts without extension are not judged{advice}: {list}",
				list = shown(&script_list, script_list.len())
			),
		);
	}
	let is_unjudged =
		|path: &&PathBuf| !check_list.iter().any(|check| check.file.selects_kept(path));
	let left_out = left_out(found);
	let (left_out_list, unknown_list): (Vec<&PathBuf>, Vec<&PathBuf>) = tool
		.given_list
		.iter()
		.filter(is_unjudged)
		.partition(|path| left_out.selects(path));
	let later_list: Vec<&PathBuf> = tool.later_list.iter().filter(is_unjudged).collect();
	for (text, file_list) in [
		(CANNOT_JUDGE, unknown_list),
		(JUDGES_WHEN_NAMED, later_list),
		(LEAVES_OUT, left_out_list),
	] {
		if !file_list.is_empty() {
			let list = shown(&file_list, SHOWN_COUNT);
			draft.note(&tool.subject, format!("{text}: {list}"));
		}
	}
}

fn judges(check: &Check, path: &Path, view: &RepositoryView) -> bool {
	check.file.selects(path)
		|| (check.file.needs_shebang(path, view.is_executable(path))
			&& view
				.script_head(path)
				.is_some_and(|head| check.file.shebang_selects(&head)))
}

fn left_out(found: Option<&Preset>) -> FileRule {
	let exclude_list: Vec<String> = found
		.map_or(&[][..], |preset| preset.file.exclude)
		.iter()
		.map(|&text| text.to_owned())
		.collect();
	FileRule::new(&exclude_list, &[]).unwrap_or_default()
}

fn shown(path_list: &[&PathBuf], count: usize) -> String {
	let name_list: Vec<String> = path_list
		.iter()
		.take(count)
		.map(|path| path.display().to_string())
		.collect();
	let rest = path_list.len().saturating_sub(name_list.len());
	let text = name_list.join(", ");
	if rest == 0 {
		text
	} else {
		format!("{text} and {rest} more")
	}
}
