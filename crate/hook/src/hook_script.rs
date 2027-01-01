use std::path::Path;

use crate::shell_word::shell_word;
use crate::{HookError, HookEvent};

pub const GUARD_VARIABLE: &str = "CHECK_HOOK";

pub(crate) const IDENTIFICATION: &str = "# check hook v";
pub(crate) const PROGRAM_MARK: &[u8] = b"\nprogram=";
pub(crate) const SETTING_MARK: &[u8] = b"\nconfig=";

const PLAIN_VERSION: u32 = 2;
const SETTING_ARGUMENT: &str = " --config=\"$config\"";
const SETTING_VERSION: u32 = 3;

pub(crate) fn hook_script(
	event: HookEvent,
	program: &Path,
	setting: Option<&Path>,
) -> Result<Vec<u8>, HookError> {
	if program.is_relative() {
		return Err(HookError::at(
			program,
			"the program written in a git hook must be an absolute path",
		));
	}
	let (version, argument) = if setting.is_some() {
		(SETTING_VERSION, SETTING_ARGUMENT)
	} else {
		(PLAIN_VERSION, "")
	};
	Ok([
		before_setting(version).as_bytes(),
		&setting.map_or_else(Vec::new, setting_line),
		before_program(event, argument).as_bytes(),
		&shell_word(program),
		after_program(event, argument).as_bytes(),
	]
	.concat())
}

fn after_program(event: HookEvent, argument: &str) -> String {
	format!(
		r#"
if [ -f "$program" ] && [ -x "$program" ]; then
	exec "$program" hook run {name}{argument} -- "$@"
fi
printf 'check: {name} hook blocked: no check program on PATH and %s cannot run: enter the dev shell or put check on PATH, then run: check hook install; if check was removed on purpose: rm "%s"\n' "$program" "$0" >&2
exit 1
"#,
		name = event.name()
	)
}

fn before_program(event: HookEvent, argument: &str) -> String {
	format!(
		r#"
found=$(command -v check)
case $found in
*/*)
	if [ -f "$found" ] && [ -x "$found" ]; then
		exec "$found" hook run {name}{argument} -- "$@"
	fi
	;;
esac
program="#,
		name = event.name()
	)
}

fn before_setting(version: u32) -> String {
	format!(
		r#"#!/bin/sh
{IDENTIFICATION}{version}
if [ "${{{GUARD_VARIABLE}+set}}" = set ]; then
	exit 0
fi
unset -f check"#
	)
}

fn setting_line(setting: &Path) -> Vec<u8> {
	[SETTING_MARK, &shell_word(setting)].concat()
}
