use crate::closest::{quoted_list, suggestion};
use crate::entry::Entry;
use crate::key::{check_key_list, is_check_key, is_option, takes};
use crate::running_version::not_known;
use crate::subject::Subject;
use crate::{Preset, SettingError};

const ALIAS_LIST: [(&str, &str); 22] = [
	("allow_env", "pass_env"),
	("args", "argument"),
	("cmd", "command"),
	("cwd", "directory"),
	("depends_on", "after"),
	("dir", "directory"),
	("disabled", "enable"),
	("entry", "command"),
	("environment", "env"),
	("extra_args", "argument"),
	("glob", "file"),
	("ignore", "exclude"),
	("include", "file"),
	("inputs", "input"),
	("matrix", "variant"),
	("needs", "after"),
	("path", "file"),
	("requires", "after"),
	("run", "command"),
	("types", "file"),
	("when", "stage"),
	("workdir", "directory"),
];

pub(crate) fn misplaced_key(entry: &Entry<'_>, help: impl Into<String>) -> SettingError {
	entry
		.key_error(format!("unknown key '{key}'", key = entry.key))
		.with_help(help)
}

pub(crate) fn unknown_key(entry: &Entry<'_>, known_list: &[&str]) -> SettingError {
	let known = format!("keys: {list}", list = known_list.join(", "));
	alias(entry.key)
		.filter(|target| known_list.contains(target))
		.map(|target| format!("did you mean '{target}'?"))
		.or_else(|| suggestion(entry.key, known_list))
		.map_or_else(
			|| {
				entry
					.key_error(not_known("key", entry.key))
					.with_help(&known)
			},
			|guess| misplaced_key(entry, format!("{guess} {known}")),
		)
}

pub(crate) fn unknown_check_key(
	entry: &Entry<'_>,
	name: &str,
	subject: Option<Subject>,
	usable_list: &[&str],
) -> SettingError {
	if holds_check(entry) {
		return misplaced_key(
			entry,
			format!(
				"a name with a dot is written [check.\"{name}.{key}\"]",
				key = entry.key
			),
		);
	}
	alias(entry.key)
		.and_then(|target| subject?.advice(target))
		.map_or_else(
			|| unknown_key(entry, usable_list),
			|advice| misplaced_key(entry, advice),
		)
}

pub(crate) fn unusable_key(
	entry: &Entry<'_>,
	name: &str,
	preset: Option<&Preset>,
	subject: Subject,
) -> Option<SettingError> {
	let option_list = preset.map_or(&[][..], |found| found.option);
	if option_list.contains(&entry.key) {
		return None;
	}
	let usable_list: Vec<&str> = check_key_list()
		.into_iter()
		.filter(|&key| takes(subject, key))
		.chain(option_list.iter().copied())
		.collect();
	if usable_list.contains(&entry.key) {
		return None;
	}
	if !is_check_key(entry.key) && !is_option(entry.key) {
		return Some(unknown_check_key(entry, name, Some(subject), &usable_list));
	}
	Some(
		entry
			.key_error(format!(
				"key '{key}' has no meaning on {subject} '{name}'",
				key = entry.key,
				subject = subject.label()
			))
			.with_help(subject.advice(entry.key).map_or_else(
				|| format!("keys: {list}", list = usable_list.join(", ")),
				str::to_owned,
			)),
	)
}

pub(crate) fn unknown_preset(entry: &Entry<'_>, name: &str, name_list: &[&str]) -> SettingError {
	suggestion(name, name_list).map_or_else(
		|| {
			entry
				.error(not_known("preset", name))
				.with_help(format!("presets: {list}", list = quoted_list(name_list)))
		},
		|guess| {
			entry
				.error(format!("unknown preset '{name}'"))
				.with_help(guess)
		},
	)
}

fn alias(key: &str) -> Option<&'static str> {
	ALIAS_LIST
		.iter()
		.find(|&&(alias, _)| alias == key)
		.map(|&(_, target)| target)
}

fn holds_check(entry: &Entry<'_>) -> bool {
	entry
		.value
		.get_ref()
		.as_table()
		.is_some_and(|table| check_key_list().iter().any(|&key| table.contains_key(key)))
}
