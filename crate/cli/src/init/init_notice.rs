use ui::prose;
use ui::resource::{diagnostic, hinted_command, path, value};
use workspace::{SettingFile, SettingOrigin};

use super::draft::{Draft, DraftCheck, MissingCheck, Note};
use crate::command::InitArgument;
use crate::failure::Failure;
use crate::screen::Screen;

pub(super) fn named_next(
	argument: &InitArgument,
	setting: &SettingFile,
	screen: &mut Screen<'_>,
) -> Result<(), Failure> {
	let shown = argument
		.config
		.as_ref()
		.unwrap_or(&setting.path)
		.display()
		.to_string();
	let config = ["--config", &shown];
	let (hook, run): (&[&str], &[&str]) = match setting.origin {
		_ if setting.is_at_the_root() => (&[], &[]),
		SettingOrigin::Root => (&[], &[]),
		SettingOrigin::Typed => (&config, &config),
		SettingOrigin::Variable => (&config, &[]),
	};
	screen.info(&[
		diagnostic(None, None, "next"),
		hinted_command(&[&["check"], run, &["--full"]].concat()),
		diagnostic(None, None, "then"),
		hinted_command(&[&["check", "hook", "install"], hook].concat()),
	])
}

pub(super) fn told(
	draft: &Draft,
	unfit_list: &[MissingCheck],
	setting: &SettingFile,
	screen: &mut Screen<'_>,
) -> Result<(), Failure> {
	if draft.check_list.is_empty() {
		screen.warning(
			prose!("no file here that a preset judges: no check is listed"),
			Some(prose!("{}", hinted_command(&["check", "list", "--preset"]))),
		)?;
	}
	for line in line_list(draft) {
		screen.warning(prose!("{}", diagnostic(None, None, &line)), None)?;
	}
	told_missing(&draft.missing_list, screen)?;
	told_suggested(&draft.suggested_list, setting, screen)?;
	told_unfit(unfit_list, setting, screen)
}

fn told_missing(missing_list: &[MissingCheck], screen: &mut Screen<'_>) -> Result<(), Failure> {
	if missing_list.is_empty() {
		return Ok(());
	}
	let text = format!(
		"your hooks need programs that are not on the PATH: {list}",
		list = joined(missing_list)
	);
	screen.warning(
		prose!("{}", diagnostic(None, None, &text)),
		Some(prose!(
			"their checks fail until the programs are there, {} names what to install",
			hinted_command(&["check", "--full"])
		)),
	)
}

fn told_suggested(
	suggested_list: &[String],
	setting: &SettingFile,
	screen: &mut Screen<'_>,
) -> Result<(), Failure> {
	if suggested_list.is_empty() {
		return Ok(());
	}
	let text = format!(
		"not among your hooks and not written, these presets fit too: {list}",
		list = suggested_list.join(", ")
	);
	screen.warning(
		prose!("{}", diagnostic(None, None, &text)),
		Some(prose!(
			"add the ones you want to the list {} of {}",
			value("preset"),
			path::file(&setting.path)
		)),
	)
}

fn told_unfit(
	unfit_list: &[MissingCheck],
	setting: &SettingFile,
	screen: &mut Screen<'_>,
) -> Result<(), Failure> {
	if unfit_list.is_empty() {
		return Ok(());
	}
	let text = format!(
		"not listed, these presets fit too but their program is not on the PATH: {list}",
		list = joined(unfit_list)
	);
	screen.warning(
		prose!("{}", diagnostic(None, None, &text)),
		Some(prose!(
			"add the programs, then the names to the list {} of {}",
			value("preset"),
			path::file(&setting.path)
		)),
	)
}

fn joined(missing_list: &[MissingCheck]) -> String {
	let mut shown_list: Vec<String> = missing_list.iter().map(with_program).collect();
	shown_list.sort_unstable();
	shown_list.dedup();
	shown_list.join(", ")
}

fn line_list(draft: &Draft) -> Vec<String> {
	let mut line_list: Vec<String> = draft.note_list.iter().map(Note::line).collect();
	line_list.extend(
		draft
			.left_out_list
			.iter()
			.map(|left_out| format!("not checked, {line}", line = left_out.line())),
	);
	if !draft.stand_in_list.is_empty() {
		line_list.push(format!(
			"presets stand in for your scripts, compare what they refuse: {list}",
			list = draft.stand_in_list.join(", ")
		));
	}
	line_list.extend(draft.companion_list.iter().map(|companion| {
		format!(
			"{subject}: install {list} beside it, without them it judges less",
			list = companion.text,
			subject = companion.subject
		)
	}));
	let whole_list = name_list(draft, |check| check.table.contains_key("input"));
	if !whole_list.is_empty() {
		line_list.push(format!(
			"every file counts as `input` of these, `check audit NAME` tells what to list instead: {whole_list}"
		));
	}
	line_list
}

fn name_list(draft: &Draft, is_wanted: impl Fn(&DraftCheck) -> bool) -> String {
	draft
		.check_list
		.iter()
		.filter(|check| is_wanted(check))
		.map(|check| check.name.as_str())
		.collect::<Vec<_>>()
		.join(", ")
}

fn with_program(missing: &MissingCheck) -> String {
	let name = &missing.name;
	if missing.program_list == [name.as_str()] {
		return name.clone();
	}
	format!("{name} ({list})", list = missing.program_list.join(", "))
}
