use std::ffi::OsString;

use app::{AppId, Environment, Exit};
use clap::error::ErrorKind;
use ui::{Stdio, Theme, prose};

use crate::command::Cli;
use crate::failure::Failure;
use crate::failure_document::failure_document;

const ERROR_START: &str = "error: ";
const JSON_FLAG: &str = "--json";
const MARKUP_FLAG: &str = "--markup";
const OPTION_END: &str = "--";
const TIP_START: &str = "tip: ";
const VALUE_FLAG_LIST: [&str; 3] = ["--color", "--glyphs", "--live"];
const VALUE_TIP: &str = "as a value, use '-- ";

pub(crate) fn json_refusal(
	app: AppId,
	theme: &'static Theme,
	argument_list: &[OsString],
) -> Option<Exit> {
	let failure = json_usage_failure(app, argument_list)?;
	let env = Environment::from_process(app);
	let mut stdio = Stdio::process(&env.ui);
	let written = stdio.machine().json(&failure_document(&failure, theme));
	Some(written.map_or(Exit::IoError, |()| failure.exit))
}

pub(crate) fn json_usage_failure(app: AppId, argument_list: &[OsString]) -> Option<Failure> {
	if !asks_json(argument_list) {
		return None;
	}
	let error = app::command::<Cli>(app, cli_core::augment)
		.try_get_matches_from(without_leading_output_flag(argument_list))
		.err()?;
	if matches!(
		error.kind(),
		ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
	) {
		return None;
	}
	Some(usage_failure(&error.render().to_string()))
}

fn asks_json(argument_list: &[OsString]) -> bool {
	argument_list
		.iter()
		.take_while(|word| *word != OPTION_END)
		.filter_map(|word| word.to_str())
		.any(|word| {
			word.strip_prefix(JSON_FLAG)
				.is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
		})
}

fn usage_failure(rendered: &str) -> Failure {
	let mut block_list = rendered.split("\n\n");
	let message = block_list
		.next()
		.unwrap_or_default()
		.trim_start_matches(ERROR_START)
		.lines()
		.map(str::trim)
		.collect::<Vec<_>>()
		.join(" ");
	let tip = block_list
		.map(str::trim)
		.filter(|block| !block.contains(VALUE_TIP))
		.find_map(|block| block.strip_prefix(TIP_START));
	let failure = Failure::usage(message);
	match tip {
		Some(text) => failure.with_plain_help(Some(text)),
		None => failure.with_help(prose!("check --help")),
	}
}

fn without_leading_output_flag(argument_list: &[OsString]) -> Vec<OsString> {
	let mut rest = argument_list.iter().skip(1).peekable();
	while let Some(word) = rest.peek().and_then(|word| word.to_str()) {
		let takes_value = VALUE_FLAG_LIST.contains(&word);
		let attached = word
			.split_once('=')
			.is_some_and(|(name, _)| VALUE_FLAG_LIST.contains(&name));
		if !(takes_value || attached || word == MARKUP_FLAG) {
			break;
		}
		let _: Option<&OsString> = rest.next();
		if takes_value {
			let _: Option<&OsString> = rest.next();
		}
	}
	argument_list
		.first()
		.into_iter()
		.chain(rest)
		.cloned()
		.collect()
}
