use std::collections::BTreeSet;

use ui::prose;
use ui::resource::{diagnostic, hinted_command, path, value};
use workspace::{SettingFile, SettingOrigin};

use super::draft::{Draft, MissingCheck};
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
	left_out_list: &[MissingCheck],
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
	let missing_list = missing_list(draft, left_out_list);
	if missing_list.is_empty() {
		return Ok(());
	}
	let text = format!(
		"left out, program not on the PATH: {list}",
		list = missing_list.join(", ")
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

fn line_list(draft: &Draft) -> Vec<String> {
	let mut line_list: Vec<String> = draft
		.note_list
		.iter()
		.map(|note| {
			format!(
				"{subject}: {text}",
				subject = note.subject,
				text = note.text
			)
		})
		.collect();
	if !draft.stand_in_list.is_empty() {
		line_list.push(format!(
			"presets stand in for your scripts, compare what they refuse: {list}",
			list = draft.stand_in_list.join(", ")
		));
	}
	let guessed_list: Vec<&str> = draft
		.check_list
		.iter()
		.filter(|check| check.table.contains_key("input"))
		.map(|check| check.name.as_str())
		.collect();
	if !guessed_list.is_empty() {
		line_list.push(format!(
			"`input` is a guess, `check audit NAME` finds what is missing: {list}",
			list = guessed_list.join(", ")
		));
	}
	line_list.extend(
		draft
			.missing_list
			.iter()
			.filter(|missing| !missing.check.table.is_empty())
			.map(|missing| {
				format!(
					"left out, program not on the PATH: {shown}, its table: {{ {keys} }}",
					keys = missing.check.key_text().trim_end().replace('\n', ", "),
					shown = with_program(missing)
				)
			}),
	);
	line_list
}

fn missing_list(draft: &Draft, left_out_list: &[MissingCheck]) -> Vec<String> {
	let is_told = |name: &str| {
		draft
			.missing_list
			.iter()
			.any(|missing| missing.check.name == name && !missing.check.table.is_empty())
	};
	let name_set: BTreeSet<String> = left_out_list
		.iter()
		.chain(&draft.missing_list)
		.filter(|missing| !is_told(&missing.check.name))
		.map(with_program)
		.collect();
	name_set.into_iter().collect()
}

pub(super) fn with_program(missing: &MissingCheck) -> String {
	let name = &missing.check.name;
	if missing.program_list == [name.as_str()] {
		return name.clone();
	}
	format!("{name} ({list})", list = missing.program_list.join(", "))
}
