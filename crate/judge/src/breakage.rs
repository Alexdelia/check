use std::path::Path;

use capture::Captured;
use finding::{Parsed, bare_message, plain_text};
use verdict::Breakage;

pub(crate) fn no_folder(program: &str, directory: &Path) -> Breakage {
	broken(format!(
		"cannot start {program}: the folder {folder} does not exist",
		folder = directory.display()
	))
}

pub(crate) fn not_started(program: &str, cause: &str) -> Breakage {
	Breakage {
		missing_program: Some(program.to_owned()),
		..broken(format!("cannot start {program}: {cause}"))
	}
}

pub(crate) fn refused(program: &str, refusal: &str) -> Breakage {
	broken(format!("{program} gave no verdict: {refusal}"))
}

pub(crate) fn unexpected_end(program: &str, captured: &Captured, parsed: &Parsed) -> Breakage {
	let end = captured.code.map_or_else(
		|| "was killed by a signal".to_owned(),
		|code| format!("ended with exit code {code}"),
	);
	let reason = parsed
		.refusal
		.clone()
		.or_else(|| reason(captured, &parsed.text))
		.map_or_else(String::new, |line| {
			format!(": {message}", message = bare_message(&line))
		});
	broken(format!("{program} {end}{reason}"))
}

pub(crate) fn unreadable(program: &str, cause: &str) -> Breakage {
	broken(format!("cannot read the output of {program}: {cause}"))
}

pub(crate) const fn broken(message: String) -> Breakage {
	Breakage {
		help: None,
		message,
		missing_program: None,
	}
}

fn line_list(text: &str) -> impl Iterator<Item = &str> {
	text.lines().map(str::trim).filter(|line| !line.is_empty())
}

fn reason(captured: &Captured, shown: &str) -> Option<String> {
	let error_text = plain_text(&captured.stderr);
	line_list(&error_text)
		.find(|line| bare_message(line) != *line && shown.contains(line))
		.or_else(|| line_list(&error_text).find(|line| shown.contains(line)))
		.or_else(|| line_list(shown).next())
		.map(str::to_owned)
}
