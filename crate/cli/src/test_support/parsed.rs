use clap::Parser as _;
use clap::error::ErrorKind;

use crate::command::Cli;
use crate::run_argument::RunArgument;

pub(crate) fn refused(word_list: &[&str]) -> ErrorKind {
	Cli::try_parse_from([&["check"], word_list].concat())
		.expect_err("the arguments are accepted")
		.kind()
}

pub(crate) fn run(word_list: &[&str]) -> RunArgument {
	Cli::try_parse_from([&["check"], word_list].concat())
		.expect("the arguments are refused")
		.run
}
