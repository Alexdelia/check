use std::ffi::{OsStr, OsString};

use clap::{CommandFactory as _, Parser as _};
use ui::prose;
use ui::resource::hinted_command;

use crate::command::Cli;
use crate::failure::Failure;

const HELP: &str = "help";
const OPTION_END: &str = "--";
const PROGRAM: &str = "check";
const RUN: &str = "run";
const SWITCH_LIST: [&str; 2] = ["fix", "plan"];

pub(crate) fn command_name_list() -> Vec<String> {
	Cli::command()
		.get_subcommands()
		.map(|command| command.get_name().to_owned())
		.chain([HELP.to_owned()])
		.collect()
}

pub(crate) fn misplaced_word(name_list: &[String], typed: &[OsString]) -> Option<Failure> {
	let command_list = command_name_list();
	name_list.iter().find_map(|name| {
		let failure = Failure::usage(format!("no check is named '{name}'"));
		if command_list.contains(name) {
			return Some(put_first(failure, name, typed));
		}
		let other_list: Vec<&str> = name_list
			.iter()
			.filter(|other| *other != name)
			.map(String::as_str)
			.collect();
		if name == RUN {
			return Some(without_run(failure, &other_list));
		}
		SWITCH_LIST.contains(&name.as_str()).then(|| {
			let flag = format!("--{name}");
			failure.with_command(&[&[PROGRAM, &flag], other_list.as_slice()].concat())
		})
	})
}

fn command_first(name: &str, typed: &[OsString]) -> Vec<String> {
	let short = vec![PROGRAM.to_owned(), name.to_owned()];
	let moved: Vec<String> = typed
		.iter()
		.filter(|word| *word != OsStr::new(name) && *word != OsStr::new(OPTION_END))
		.map(|word| word.to_string_lossy().into_owned())
		.collect();
	let whole = [short.as_slice(), &moved].concat();
	if Cli::try_parse_from(&whole).is_ok() {
		whole
	} else {
		short
	}
}

fn put_first(failure: Failure, name: &str, typed: &[OsString]) -> Failure {
	let argv = command_first(name, typed);
	let word_list: Vec<&str> = argv.iter().map(String::as_str).collect();
	failure.with_help(prose!(
		"put the command first: {}",
		hinted_command(&word_list)
	))
}

fn without_run(failure: Failure, other_list: &[&str]) -> Failure {
	failure.with_help(if other_list.is_empty() {
		prose!("check runs without a command: check [NAME]")
	} else {
		prose!(
			"check runs without a command: {}",
			hinted_command(&[&[PROGRAM], other_list].concat())
		)
	})
}
