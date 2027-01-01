use crate::key::{Key, KeyPlace, key};
use crate::value_kind::ValueKind;

pub(crate) const EDITION_LIST: &[&str] = &["2015", "2018", "2021", "2024"];
pub(super) const LIST: &[Key] = &[
	option(
		"ascii",
		&["commit-message"],
		ValueKind::Boolean,
		"only ASCII, default `true`",
	),
	option(
		"attribute",
		&["nix-build"],
		ValueKind::FilledTextList,
		"flake outputs to build, needed",
	),
	option(
		"body",
		&["commit-message"],
		ValueKind::Boolean,
		"the message may have a body, default `false`",
	),
	option(
		"edition",
		&["rustfmt"],
		ValueKind::Choice(EDITION_LIST),
		"edition of every file, default the one of its package",
	),
	option(
		"function",
		&["coverage"],
		ValueKind::Percentage,
		"functions that must be covered, in percent, default 100",
	),
	option(
		"limit",
		&["commit-message"],
		ValueKind::Count,
		"letters of the first line, default 80",
	),
	option(
		"limit",
		&["file-size"],
		ValueKind::Count,
		"lines of a file, default 300",
	),
	option(
		"limit",
		&["large-file"],
		ValueKind::ByteSize,
		"size of a file, default `\"1 MiB\"`",
	),
	option(
		"line",
		&["coverage"],
		ValueKind::Percentage,
		"lines that must be covered, in percent, default 100",
	),
	option(
		"lint",
		&["clippy"],
		ValueKind::FilledTextList,
		"lint options behind `--`: `[\"--deny\", \"clippy::todo\"]`",
	),
	option(
		"message",
		&["pattern"],
		ValueKind::FilledText,
		"text of a finding",
	),
	option(
		"pattern",
		&["commit-message"],
		ValueKind::Regex,
		"expression the message must match",
	),
	option(
		"pattern",
		&["pattern"],
		ValueKind::Regex,
		"expression no file may match, needed",
	),
	option(
		"profile",
		&["coverage", "test"],
		ValueKind::FilledText,
		"nextest profile",
	),
	option(
		"region",
		&["coverage"],
		ValueKind::Percentage,
		"regions that must be covered, in percent, default 100",
	),
];

const fn option(
	name: &'static str,
	preset_list: &'static [&'static str],
	value: ValueKind,
	text: &'static str,
) -> Key {
	key(name, KeyPlace::Option(preset_list), value, text)
}
