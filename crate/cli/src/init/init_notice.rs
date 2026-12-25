use std::path::Path;

use setting::{FILE_NAME, LeftOut, preset};
use ui::prose;
use ui::resource::{diagnostic, hinted_command, path, value};

use super::draft::Draft;
use crate::failure::Failure;
use crate::screen::Screen;

pub(super) fn named_next(screen: &mut Screen<'_>) -> Result<(), Failure> {
	screen.info(&[
		diagnostic(None, None, "next"),
		hinted_command(&["check", "--full"]),
		diagnostic(None, None, "then"),
		hinted_command(&["check", "hook", "install"]),
	])
}

pub(super) fn told(
	draft: &Draft,
	left_out_list: &[LeftOut],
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
			path::file(Path::new(FILE_NAME))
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
			.filter(|check| !check.table.is_empty())
			.map(|check| {
				format!(
					"left out, program not on the PATH: {shown}, its table: {{ {keys} }}",
					shown = with_program(&check.name),
					keys = check.key_text().trim_end().replace('\n', ", ")
				)
			}),
	);
	line_list
}

fn missing_list(draft: &Draft, left_out_list: &[LeftOut]) -> Vec<String> {
	let is_told = |name: &str| {
		draft
			.missing_list
			.iter()
			.any(|check| check.name == name && !check.table.is_empty())
	};
	let mut name_list: Vec<&str> = left_out_list
		.iter()
		.map(|left_out| left_out.preset.as_str())
		.chain(draft.missing_list.iter().map(|check| check.name.as_str()))
		.filter(|name| !is_told(name))
		.collect();
	name_list.sort_unstable();
	name_list.dedup();
	name_list.into_iter().map(with_program).collect()
}

fn with_program(name: &str) -> String {
	match preset(name).and_then(|found| found.program) {
		Some(program) if program != name => format!("{name} ({program})"),
		_ => name.to_owned(),
	}
}
