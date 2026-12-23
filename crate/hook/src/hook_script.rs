use std::path::Path;

use crate::shell_word::shell_word;
use crate::{HookError, HookEvent};

pub const GUARD_VARIABLE: &str = "CHECK_HOOK";

pub(crate) const IDENTIFICATION: &str = "# check hook v";

const VERSION: u32 = 2;

pub(crate) fn hook_script(event: HookEvent, program: &Path) -> Result<Vec<u8>, HookError> {
	if program.is_relative() {
		return Err(HookError::at(
			program,
			"the program written in a git hook must be an absolute path",
		));
	}
	let before_program = before_program(event);
	let after_program = after_program(event);
	Ok([
		before_program.as_bytes(),
		&shell_word(program),
		after_program.as_bytes(),
	]
	.concat())
}

fn after_program(event: HookEvent) -> String {
	format!(
		r#"
if [ -f "$program" ] && [ -x "$program" ]; then
	exec "$program" hook run {name} -- "$@"
fi
printf 'check: {name} hook blocked: no check program on PATH and %s cannot run: enter the dev shell or put check on PATH, then run: check hook install\n' "$program" >&2
exit 1
"#,
		name = event.name()
	)
}

fn before_program(event: HookEvent) -> String {
	format!(
		r#"#!/bin/sh
{IDENTIFICATION}{VERSION}
if [ "${{{GUARD_VARIABLE}+set}}" = set ]; then
	exit 0
fi
unset -f check
found=$(command -v check)
case $found in
*/*)
	if [ -f "$found" ] && [ -x "$found" ]; then
		exec "$found" hook run {name} -- "$@"
	fi
	;;
esac
program="#,
		name = event.name()
	)
}
