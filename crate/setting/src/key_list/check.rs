use crate::key::{Key, KeyPlace, key};
use crate::subject::Subject;
use crate::value_kind::ValueKind;

const COMMAND: KeyPlace = KeyPlace::Check(&[
	Subject::Command,
	Subject::PresetCommand,
	Subject::PresetFolder,
]);
const EVERY_CHECK: KeyPlace = KeyPlace::Check(&[
	Subject::Command,
	Subject::Format,
	Subject::Message,
	Subject::Policy,
	Subject::PresetCommand,
	Subject::PresetFolder,
	Subject::PresetFormat,
	Subject::Test,
]);
const NO_MESSAGE: KeyPlace = KeyPlace::Check(&[
	Subject::Command,
	Subject::Format,
	Subject::Policy,
	Subject::PresetCommand,
	Subject::PresetFolder,
	Subject::PresetFormat,
	Subject::Test,
]);
const OWN_COMMAND: KeyPlace = KeyPlace::Check(&[Subject::Command]);
const PRESET: KeyPlace = KeyPlace::Check(&[
	Subject::Message,
	Subject::Policy,
	Subject::PresetCommand,
	Subject::PresetFolder,
	Subject::PresetFormat,
	Subject::Test,
]);
const PRESET_TOOL: KeyPlace = KeyPlace::Check(&[
	Subject::PresetCommand,
	Subject::PresetFolder,
	Subject::PresetFormat,
	Subject::Test,
]);
const TOOL: KeyPlace = KeyPlace::Check(&[
	Subject::Command,
	Subject::Format,
	Subject::PresetCommand,
	Subject::PresetFolder,
	Subject::PresetFormat,
	Subject::Test,
]);

pub(super) const LIST: &[Key] = &[
	key(
		"after",
		EVERY_CHECK,
		ValueKind::NameList,
		"checks that end first. It orders only: a file an earlier check made and you deleted (or a fresh clone lacks) is not made again while that check is stored. Let the later command make it, or give the earlier one `cache = false`",
	),
	key(
		"argument",
		PRESET_TOOL,
		ValueKind::StringList,
		"arguments of a preset, in front of the files",
	),
	key(
		"batch",
		OWN_COMMAND,
		ValueKind::Boolean,
		"several files per process, default `false`",
	),
	key(
		"cache",
		EVERY_CHECK,
		ValueKind::Cache,
		"`false`: never stored; or how long a pass is good: `\"24h\"`, it ends up to a 16th of that time earlier. `true` or a time is your promise that the result depends on nothing `check` cannot see: it is stored also without a trace and after the command used the network",
	),
	key(
		"command",
		OWN_COMMAND,
		ValueKind::Command,
		"program and arguments; `{file}`, `{root}`, `{variant}` are replaced",
	),
	key(
		"config",
		PRESET_TOOL,
		ValueKind::OutsidePath,
		"configuration file of a preset",
	),
	key(
		"description",
		EVERY_CHECK,
		ValueKind::Text,
		"text of `check list`",
	),
	key(
		"directory",
		TOOL,
		ValueKind::Path,
		"folder the command runs in, default the root, or the one a preset finds",
	),
	key(
		"enable",
		EVERY_CHECK,
		ValueKind::Boolean,
		"`false`: the check is off",
	),
	key(
		"env",
		TOOL,
		ValueKind::EnvironmentMap,
		"variables that are set; `{root}`, `{tmp}` are replaced",
	),
	Key {
		goes: Some("the command is given no files"),
		..key(
			"exclude",
			NO_MESSAGE,
			ValueKind::Exclusion,
			"files the command is not given, by pattern or `{ regex = \"..\" }`. One it reads all the same still counts, `input = [\"!..\"]` ends that. Without effect on a `command` without `file` and `marker`",
		)
	},
	key(
		"file",
		NO_MESSAGE,
		ValueKind::FileList,
		"files given to the command, 1 result each. On a preset: these names instead of its own; scripts it finds by their first line stay, below the folders named. `{ regex = \"..\" }` keeps of them only what matches",
	),
	key(
		"finding_exit",
		COMMAND,
		ValueKind::ExitList,
		"exit codes that mean findings, default all that do not mean passed",
	),
	key(
		"fix",
		COMMAND,
		ValueKind::Command,
		"command that repairs what `command` reports",
	),
	key(
		"format",
		KeyPlace::Check(&[Subject::Format]),
		ValueKind::Command,
		"formatter that rewrites the files it is given",
	),
	key("hint", EVERY_CHECK, ValueKind::Text, "text below a failure"),
	Key {
		goes: Some("is the default now"),
		..key(
			"input",
			TOOL,
			ValueKind::Input,
			"needed with `file` or `format`: the files the command reads beside its own, `[]` for none; with `marker`: those it reads. Without these keys what a command reads is traced by itself, and `input` names files that count too. `\"!log/\"` never counts, even when read, except the configuration of a preset and, where nothing is traced, a file the command names, `\"!~/.cache/app/\"` the same below the home; alone: every other file counts, a preset keeps its own",
		)
	},
	key(
		"lane",
		EVERY_CHECK,
		ValueKind::Text,
		"checks of 1 lane never run at the same time",
	),
	key(
		"marker",
		KeyPlace::Check(&[
			Subject::Command,
			Subject::PresetCommand,
			Subject::PresetFolder,
		]),
		ValueKind::Marker,
		"1 run per folder that holds a file of this name; `exclude` of the same check takes whole folders away",
	),
	key(
		"network",
		TOOL,
		ValueKind::Boolean,
		"the result depends on the outside world, `--offline` leaves it out",
	),
	key(
		"parser",
		COMMAND,
		ValueKind::Parser,
		"how findings are read: a tool, `gcc` for `path:line: text`, `github`, `json`, `sarif`, or `{ pattern = \"..\" }`; `raw` reads none",
	),
	key(
		"pass_env",
		TOOL,
		ValueKind::VariableList,
		"variables let through from the caller, by name or pattern",
	),
	key(
		"pass_exit",
		COMMAND,
		ValueKind::ExitList,
		"exit codes that mean passed, default `[0]`",
	),
	key(
		"preset",
		PRESET,
		ValueKind::Text,
		"preset to start from, default the name of the check",
	),
	key(
		"program",
		TOOL,
		ValueKind::NameList,
		"other programs whose version matters",
	),
	Key {
		goes: Some("it takes the processors that are free"),
		..key(
			"slot",
			EVERY_CHECK,
			ValueKind::Count,
			"processors a tool with threads of its own takes, default 1; not for a cargo preset, it starts with 4, takes free ones, and 1/4 of them stay free",
		)
	},
	key(
		"stage",
		EVERY_CHECK,
		ValueKind::Stage,
		"`commit`, `push`, `manual`, `message`",
	),
	key(
		"target",
		KeyPlace::Check(&[Subject::PresetFolder]),
		ValueKind::StringList,
		"what a preset that judges folders is given, instead of its own words; `{file}`: every file of the folder",
	),
	key(
		"timeout",
		EVERY_CHECK,
		ValueKind::Duration,
		"time limit, default the one at the top",
	),
	key(
		"variant",
		COMMAND,
		ValueKind::VariantList,
		"1 run per list of arguments, all must pass",
	),
	key(
		"warning_fails",
		COMMAND,
		ValueKind::Boolean,
		"a warning is a failure",
	),
];
