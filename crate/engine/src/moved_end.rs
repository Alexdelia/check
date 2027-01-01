use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use setting::Check;
use verdict::Breakage;

use crate::attempt::ATTEMPT_LIMIT;
use crate::check_end::{CheckEnd, Verdict, Warning};
use crate::left_out::left_out_text;
use crate::named_path::named_path_list;

const HISTORY: &str = "the git history";
const SEPARATOR: &str = ", ";
const UNKNOWN: &str = "a file it reads";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Cause {
	Check,
	History,
	Unknown,
}

pub(crate) fn lost_end(check: &Check, end: CheckEnd, path_set: &BTreeSet<PathBuf>) -> CheckEnd {
	let names = named_path_list(path_set, SEPARATOR);
	let verb = if path_set.len() > 1 { "are" } else { "is" };
	broken(
		end,
		format!(
			"{names}, which git tracks, {verb} gone since this check ran, and the check looks for it by name"
		),
		format!(
			"bring it back with git restore; if the check removes it: {exclude}",
			exclude = left_out_text(check, path_set)
		),
	)
}

pub(crate) fn blamed_end(check: &Check, end: CheckEnd, path_set: &BTreeSet<PathBuf>) -> CheckEnd {
	broken(
		end,
		format!(
			"it changed {names}, which git tracks",
			names = named_path_list(path_set, SEPARATOR)
		),
		format!(
			"commit what it writes, or {exclude}",
			exclude = left_out_text(check, path_set)
		),
	)
}

fn broken(end: CheckEnd, message: String, help: String) -> CheckEnd {
	CheckEnd {
		verdict: Verdict::Broken(Breakage {
			help: Some(help),
			message,
			missing_program: None,
		}),
		..end
	}
}

pub(crate) fn restless_end(
	check: &Check,
	end: CheckEnd,
	path_set: &BTreeSet<PathBuf>,
	cause: Cause,
) -> CheckEnd {
	let named = match cause {
		Cause::Check => {
			let names = named_path_list(path_set, SEPARATOR);
			let exclude = left_out_text(check, path_set);
			return broken(
				end,
				format!("it changes {names}, which it reads, in each run: no verdict"),
				format!("make it write the same text each time, or {exclude}"),
			);
		}
		Cause::History if path_set.is_empty() => HISTORY.to_owned(),
		Cause::Unknown if path_set.is_empty() => UNKNOWN.to_owned(),
		Cause::History | Cause::Unknown => named_path_list(path_set, SEPARATOR),
	};
	let verb = if path_set.len() > 1 { "keep" } else { "keeps" };
	let help = if path_set.is_empty() {
		"run it again when nothing else works on the files".to_owned()
	} else {
		format!(
			"stop what writes it (it may be the check itself), or {exclude}",
			exclude = left_out_text(check, path_set)
		)
	};
	broken(
		end,
		format!("{named} {verb} changing: judged {ATTEMPT_LIMIT} times, no verdict"),
		help,
	)
}

pub(crate) fn unproven_end(check: &Check, end: CheckEnd, path_set: &BTreeSet<PathBuf>) -> CheckEnd {
	if path_set.is_empty() {
		return end;
	}
	let warning = Warning {
		help: Some(format!(
			"if the check writes it: {exclude}",
			exclude = left_out_text(check, path_set)
		)),
		message: format!(
			"{names} changed during the run, maybe by the check: result not stored",
			names = named_path_list(path_set, SEPARATOR)
		),
		names_check: false,
	};
	CheckEnd {
		warning_list: end.warning_list.into_iter().chain([warning]).collect(),
		..end
	}
}

pub(crate) fn unsure_end(end: CheckEnd, error: &io::Error) -> CheckEnd {
	CheckEnd {
		finding_list: end.finding_list,
		left_out: end.left_out,
		text: end.text,
		..CheckEnd::broken(format!(
			"cannot tell whether a file changed during the run: {error}"
		))
	}
}
