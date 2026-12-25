use std::collections::BTreeSet;
use std::ffi::OsStr;

use crate::name_pattern::matches;
use crate::variable_name::is_barred;

const NAMED_LIMIT: usize = 3;
const SESSION_LIST: [&str; 43] = [
	"BASH*",
	"CHECK_*",
	"COLORTERM",
	"COLUMNS",
	"DBUS_*",
	"DESKTOP_*",
	"DIRENV_*",
	"DISPLAY",
	"EDITOR",
	"HISTCONTROL",
	"HISTFILE*",
	"HISTSIZE",
	"HOME",
	"HOST",
	"HOSTNAME",
	"INVOCATION_ID",
	"IN_NIX_SHELL",
	"JOURNAL_STREAM",
	"LANG",
	"LANGUAGE",
	"LC_*",
	"LESS*",
	"LINES",
	"LOGNAME",
	"LS_COLORS",
	"MAIL",
	"MANPATH",
	"NIX_BUILD_*",
	"OLDPWD",
	"PAGER",
	"PROMPT*",
	"PWD",
	"SHELL",
	"SHLVL",
	"SSH_*",
	"TERM*",
	"USER*",
	"VISUAL",
	"WAYLAND_*",
	"WINDOWID",
	"XAUTHORITY",
	"XDG_*",
	"ZSH*",
];
const SHORTEST_NAME: usize = 4;

fn is_plain_word(name: &str) -> bool {
	!name.contains('_') && name.contains(|letter: char| letter.is_lowercase())
}

pub(crate) fn is_told(name: &str) -> bool {
	name.chars().count() >= SHORTEST_NAME
		&& !is_plain_word(name)
		&& !is_barred(OsStr::new(name))
		&& !SESSION_LIST
			.iter()
			.any(|pattern| matches(pattern, OsStr::new(name)))
}

pub(crate) fn named_list(text: &str, is_withheld: impl Fn(&str) -> bool) -> Vec<String> {
	let found_set: BTreeSet<&str> = text
		.split(|letter: char| letter != '_' && !letter.is_alphanumeric())
		.filter(|word| is_withheld(word))
		.collect();
	found_set
		.into_iter()
		.take(NAMED_LIMIT)
		.map(str::to_owned)
		.collect()
}
