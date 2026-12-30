use std::iter::once;

use capture::Captured;
use capture::test_support::ScriptedCapture;

use crate::git_env::{Config, STEADY_CONFIG_LIST, config_argument_list};

pub(crate) fn steady_answer(
	capture: ScriptedCapture,
	place_list: &[&str],
	extra_list: &[Config],
	command: &[&str],
	captured: Captured,
) -> ScriptedCapture {
	let config_list = config_argument_list(&[STEADY_CONFIG_LIST.as_slice(), extra_list].concat());
	let argv: Vec<&str> = once(&"git")
		.chain(place_list)
		.copied()
		.chain(config_list.iter().map(String::as_str))
		.chain(command.iter().copied())
		.collect();
	capture.answer(&argv, captured)
}
