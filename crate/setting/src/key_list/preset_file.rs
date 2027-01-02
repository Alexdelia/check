use crate::key::{Key, KeyPlace, key};
use crate::value_kind::ValueKind;

const KIND_LIST: &[&str] = &["cargo", "output", "policy", "rustfmt", "test"];
pub(super) const LIST: &[Key] = &[
	preset(
		"also_read",
		ValueKind::FilledTextList,
		"shared files that count, but are no sign of use and choose no folder",
	),
	preset(
		"config",
		ValueKind::FilledTextList,
		"files of the tool itself; `name#table`: a shared file, its own only when it holds this table",
	),
	preset(
		"config_flag",
		ValueKind::Text,
		"option that takes the value of the key `config`",
	),
	preset(
		"config_given",
		ValueKind::Boolean,
		"the nearest file of `config` is handed over with `config_flag`, also one without the table of the tool",
	),
	preset(
		"config_word",
		ValueKind::FilledTextList,
		"other options that give a configuration in `argument`; the tool then starts in the root",
	),
	preset(
		"copied",
		ValueKind::Boolean,
		"the files are copied to a private folder, that is given",
	),
	preset(
		"exclude_given",
		ValueKind::Section,
		"patterns of the configuration the tool does not ask for a file it is given, joined with `|`",
	),
	preset(
		"home",
		ValueKind::FilledTextList,
		"configuration outside of the project: `$XDG_CONFIG_HOME/..` or below the home folder",
	),
	preset(
		"kind",
		ValueKind::Choice(KIND_LIST),
		"code that adds what is no value",
	),
	preset(
		"listing",
		ValueKind::Boolean,
		"the names of the files of the project count",
	),
	preset(
		"optional_program",
		ValueKind::FilledTextList,
		"programs the tool starts when they are there",
	),
	preset(
		"package_env",
		ValueKind::FilledTextList,
		"variables that name packages the tool reads",
	),
	preset(
		"replaces",
		ValueKind::ReplacementList,
		"read by `check init` only: hooks this preset stands for, each `{ id = [\"..\"], source = [\"owner/name\"] }`",
	),
	preset(
		"shebang",
		ValueKind::FilledTextList,
		"a file without a known name counts when its first line starts one of these",
	),
	preset(
		"start",
		ValueKind::Choice(START_LIST),
		"where the tool starts",
	),
	preset(
		"target_key",
		ValueKind::FilledTextList,
		"keys of the configuration that name the target; one is there: `target` adds no word",
	),
	preset("text", ValueKind::Boolean, "only text files"),
	preset(
		"unit",
		ValueKind::Choice(UNIT_LIST),
		"1 verdict per `\"file\"`, or per `\"folder\"` that `start` finds",
	),
	key(
		"flag",
		KeyPlace::ExcludeGiven,
		ValueKind::Text,
		"option that takes the patterns",
	),
	key(
		"key",
		KeyPlace::ExcludeGiven,
		ValueKind::FilledTextList,
		"keys of the configuration that hold patterns",
	),
	key(
		"nix",
		KeyPlace::Package,
		ValueKind::FilledTextList,
		"packages of nixpkgs",
	),
	key(
		"id",
		KeyPlace::Replacement,
		ValueKind::FilledTextList,
		"ids of the hooks",
	),
	key(
		"source",
		KeyPlace::Replacement,
		ValueKind::FilledTextList,
		"repositories the hooks come from, `owner/name`",
	),
];
const START_LIST: &[&str] = &["nearest", "outermost", "root"];
const UNIT_LIST: &[&str] = &["file", "folder"];

const fn preset(name: &'static str, value: ValueKind, text: &'static str) -> Key {
	key(name, KeyPlace::Preset, value, text)
}
