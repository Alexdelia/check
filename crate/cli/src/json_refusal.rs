use std::ffi::OsString;

use app::{AppId, Environment, Exit};
use clap::error::ErrorKind;
use ui::{Stdio, Theme, prose};

use crate::failure::Failure;
use crate::failure_document::failure_document;
use crate::usage_error::{has_value_tip, usage_error};

const ERROR_START: &str = "error: ";
const JSON_FLAG: &str = "--json";
const OPTION_END: &str = "--";
const TIP_START: &str = "tip: ";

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
	let error = usage_error(app, argument_list)?;
	if matches!(
		error.kind(),
		ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
	) {
		return None;
	}
	Some(usage_failure(&error.render().to_string()))
}

pub(crate) fn asks_json(argument_list: &[OsString]) -> bool {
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
		.filter(|block| !has_value_tip(block))
		.find_map(|block| block.strip_prefix(TIP_START));
	let failure = Failure::usage(message);
	match tip {
		Some(text) => failure.with_plain_help(Some(text)),
		None => failure.with_help(prose!("check --help")),
	}
}
