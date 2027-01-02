use std::path::Path;

use finding::{Parsed, Parser, bare_message, is_good_tap_result};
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

pub(crate) fn too_many_file(folder: &Path, count: usize) -> String {
	let shown = if folder.as_os_str().is_empty() {
		Path::new(".")
	} else {
		folder
	};
	format!(
		"{shown}: the names of {count} files are too long for 1 command, 'exclude' takes files away",
		shown = shown.display()
	)
}

pub(crate) fn unexpected_end(
	program: &str,
	parser: &Parser,
	code: Option<i32>,
	parsed: &Parsed,
) -> Breakage {
	let end = code.map_or_else(
		|| "was killed by a signal".to_owned(),
		|known| format!("ended with exit code {known}"),
	);
	let reason = parsed
		.refusal
		.clone()
		.or_else(|| parsed.error_line.clone())
		.or_else(|| first_line(&parsed.text, parser))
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

fn first_line(text: &str, parser: &Parser) -> Option<String> {
	text.lines()
		.map(str::trim)
		.filter(|line| *parser != Parser::Tap || !is_good_tap_result(line))
		.find(|line| !line.is_empty())
		.map(str::to_owned)
}
