use crate::key::{Key, KeyPlace, key};
use crate::value_kind::ValueKind;

pub(super) const LIST: &[Key] = &[
	root(
		"base",
		ValueKind::Branch,
		"branch or revision the work is compared with, default the main branch of the remote",
	),
	root(
		"check",
		ValueKind::CheckMap,
		"checks, each a table `[check.<name>]`",
	),
	root(
		"exclude",
		ValueKind::Exclusion,
		"files no check is given, and folders no `marker` finds; what a tool reads all the same still counts",
	),
	root(
		"extend",
		ValueKind::OutsidePathList,
		"setting files read first, this one on top",
	),
	root("hook", ValueKind::Section, "what the git hooks do"),
	root(
		"minimum_version",
		ValueKind::Version,
		"oldest `check` that may read this file",
	),
	root("preset", ValueKind::PresetList, "presets used as they are"),
	root("shell", ValueKind::Section, "where the programs come from"),
	root(
		"timeout",
		ValueKind::Duration,
		"time limit of each check, default `\"9m\"`",
	),
	key(
		"fix",
		KeyPlace::Hook,
		ValueKind::Boolean,
		"the commit hook repairs formatting and stages it, default `true`",
	),
	key(
		"protect",
		KeyPlace::Hook,
		ValueKind::NameList,
		"branches the commit hook refuses a commit on: names, or patterns as in `file`",
	),
	key(
		"attribute",
		KeyPlace::Shell,
		ValueKind::Text,
		"another dev shell than the default one",
	),
	key(
		"command",
		KeyPlace::Shell,
		ValueKind::Command,
		"starts a program in the environment; not together with `nix`",
	),
	key(
		"config",
		KeyPlace::Shell,
		ValueKind::Boolean,
		"`true`: the setting is written in nix",
	),
	key(
		"input",
		KeyPlace::Shell,
		ValueKind::PatternList,
		"more files that count for the dev shell of a flake",
	),
	key(
		"nix",
		KeyPlace::Shell,
		ValueKind::NixSource,
		"`true`: the dev shell of `flake.nix`; or a file such as `\"shell.nix\"`",
	),
	key(
		"pass_env",
		KeyPlace::Shell,
		ValueKind::VariableList,
		"variables of the caller the command needs, beside `HOME`, `PATH`, `XDG_*`, proxies and its own (`MISE_*` for `mise`)",
	),
];

const fn root(name: &'static str, value: ValueKind, text: &'static str) -> Key {
	key(name, KeyPlace::Root, value, text)
}
