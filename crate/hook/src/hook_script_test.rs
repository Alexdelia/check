use std::path::Path;

use crate::HookEvent;
use crate::hook_script::hook_script;

const PROGRAM: &str = "/it's here/check";

const VERSION_2: &str = r#"#!/bin/sh
# check hook v2
if [ "${CHECK_HOOK+set}" = set ]; then
	exit 0
fi
unset -f check
found=$(command -v check)
case $found in
*/*)
	if [ -f "$found" ] && [ -x "$found" ]; then
		exec "$found" hook run pre-push -- "$@"
	fi
	;;
esac
program='/it'\''s here/check'
if [ -f "$program" ] && [ -x "$program" ]; then
	exec "$program" hook run pre-push -- "$@"
fi
printf 'check: pre-push hook blocked: no check program on PATH and %s cannot run: enter the dev shell or put check on PATH, then run: check hook install; if check was removed on purpose: rm "%s"\n' "$program" "$0" >&2
exit 1
"#;

const VERSION_3: &str = r#"#!/bin/sh
# check hook v3
if [ "${CHECK_HOOK+set}" = set ]; then
	exit 0
fi
unset -f check
config='dx/it'\''s here/check.toml'
found=$(command -v check)
case $found in
*/*)
	if [ -f "$found" ] && [ -x "$found" ]; then
		exec "$found" hook run pre-push --config="$config" -- "$@"
	fi
	;;
esac
program='/it'\''s here/check'
if [ -f "$program" ] && [ -x "$program" ]; then
	exec "$program" hook run pre-push --config="$config" -- "$@"
fi
printf 'check: pre-push hook blocked: no check program on PATH and %s cannot run: enter the dev shell or put check on PATH, then run: check hook install; if check was removed on purpose: rm "%s"\n' "$program" "$0" >&2
exit 1
"#;

fn script(setting: Option<&str>) -> String {
	let script = hook_script(
		HookEvent::PrePush,
		Path::new(PROGRAM),
		setting.map(Path::new),
	);
	String::from_utf8(script.unwrap()).unwrap()
}

#[test]
fn script_of_version_2_never_changes() {
	assert_eq!(script(None), VERSION_2);
}

#[test]
fn script_of_version_3_carries_the_setting() {
	assert_eq!(script(Some("dx/it's here/check.toml")), VERSION_3);
}

#[test]
fn relative_program_is_refused() {
	let error = hook_script(HookEvent::PrePush, Path::new("bin/check"), None).unwrap_err();
	assert_eq!(
		error.message,
		"bin/check: the program written in a git hook must be an absolute path"
	);
}
