use std::path::{Path, PathBuf};
use std::time::Duration;

use finding::Parser;
use policy::{CommitMessage, Policy, ProhibitedPattern};

use crate::{
	CacheRule, FileArgument, Kind, Preset, PresetFile, PresetInput, PresetReach, PresetUnit, Stage,
	TestRule, ToolCommand, ToolFormat,
};

const ANY_FILE: PresetFile = PresetFile {
	exclude: &[],
	include: &["**"],
	shebang: &[],
	text: true,
};

const BASE: Preset = Preset {
	build: |_| Ok(newline()),
	cache: CacheRule::Content,
	config_detect: &[],
	config_place: &[],
	description: "sample",
	detect: &[],
	env: &[],
	file: ANY_FILE,
	hint: None,
	lane: None,
	name: "",
	network: false,
	option: &[],
	program: None,
	reach: |_| PresetReach::default(),
	slot: None,
	stage: Stage::Commit,
	unit: PresetUnit::File,
};

pub(crate) const SAMPLE_PRESET_LIST: &[Preset] = &[
	Preset {
		name: "newline",
		..BASE
	},
	Preset {
		build: limit,
		detect: &["*.sh"],
		name: "limit",
		option: &["limit"],
		..BASE
	},
	Preset {
		build: |_| Ok(message()),
		name: "message",
		stage: Stage::Message,
		..BASE
	},
	Preset {
		build: pattern,
		detect: &["**"],
		name: "pattern",
		option: &["pattern"],
		..BASE
	},
	Preset {
		build: |input| Ok(shell_lint(input)),
		description: "find mistakes in shell scripts",
		detect: &["*.sh"],
		env: &["LINT_OPTION"],
		file: PresetFile {
			exclude: &["*.generated.sh"],
			include: &["*.sh", "*.bash"],
			shebang: &["sh", "bash"],
			text: false,
		},
		hint: Some("read the wiki"),
		name: "shell-lint",
		program: Some("shell-lint"),
		..BASE
	},
	Preset {
		build: |_| Ok(tidy()),
		detect: &["*.nix"],
		file: PresetFile {
			include: &["*.nix"],
			..ANY_FILE
		},
		name: "tidy",
		program: Some("tidy"),
		..BASE
	},
	Preset {
		build: |input| Ok(suite(input)),
		detect: &["Cargo.toml"],
		file: PresetFile {
			exclude: &["*.md"],
			..ANY_FILE
		},
		lane: Some("cargo"),
		name: "suite",
		option: &["lint"],
		program: Some("cargo"),
		slot: Some(4),
		stage: Stage::Push,
		unit: PresetUnit::Project,
		..BASE
	},
	Preset {
		build: |_| Ok(web()),
		name: "web",
		network: true,
		stage: Stage::Push,
		unit: PresetUnit::Project,
		..BASE
	},
	Preset {
		build: |_| Ok(web()),
		cache: CacheRule::For(Duration::from_mins(5)),
		name: "web-short",
		network: true,
		stage: Stage::Push,
		unit: PresetUnit::Project,
		..BASE
	},
	Preset {
		build: |input| Ok(unit_test(input)),
		name: "unit-test",
		stage: Stage::Push,
		unit: PresetUnit::Project,
		..BASE
	},
	Preset {
		build: |input| Ok(reader(input)),
		name: "reader",
		..BASE
	},
];

fn argument_list(input: &PresetInput<'_>, default: &[&str]) -> Vec<String> {
	input.argument.map_or_else(
		|| default.iter().map(|&text| text.to_owned()).collect(),
		<[String]>::to_vec,
	)
}

fn argv(before: &[&str], middle: Vec<String>, after: &[&str]) -> Vec<String> {
	let owned =
		|list: &[&str]| -> Vec<String> { list.iter().map(|&text| text.to_owned()).collect() };
	[owned(before), middle, owned(after)].concat()
}

fn limit(input: &PresetInput<'_>) -> Result<Kind, String> {
	let limit = match input.option_map.get("limit") {
		Some(value) => value
			.as_integer()
			.and_then(|given| usize::try_from(given).ok())
			.ok_or_else(|| format!("'limit' must be an integer, found {value}"))?,
		None => 300,
	};
	Ok(Kind::Policy(Policy::FileSize { limit }))
}

fn message() -> Kind {
	Kind::Policy(Policy::CommitMessage(CommitMessage {
		ascii: true,
		body: false,
		limit: 80,
		pattern: None,
	}))
}

fn newline() -> Kind {
	Kind::Policy(Policy::FinalNewline)
}

fn pattern(input: &PresetInput<'_>) -> Result<Kind, String> {
	let given = input
		.option_map
		.get("pattern")
		.and_then(toml::Value::as_str)
		.ok_or("missing option 'pattern', a regular expression")?;
	Ok(Kind::Policy(Policy::Pattern(ProhibitedPattern {
		message: None,
		pattern: given.to_owned(),
	})))
}

fn reader(input: &PresetInput<'_>) -> Kind {
	let edition = (input.read)(Path::new("broken.toml")).unwrap_or_default();
	Kind::Format(ToolFormat {
		argv: vec!["reader".to_owned(), edition],
		..ToolFormat::default()
	})
}

fn shell_lint(input: &PresetInput<'_>) -> Kind {
	let config = input
		.config_argument()
		.into_iter()
		.flat_map(|path| ["--config".to_owned(), path]);
	let middle = config.chain(argument_list(input, &["--strict"])).collect();
	Kind::Command(ToolCommand {
		argv: argv(&["shell-lint", "--json"], middle, &["--"]),
		config_path_list: input.config.map(PathBuf::from).into_iter().collect(),
		file_argument: FileArgument::Append,
		finding_exit_list: vec![1, 2],
		parser: Parser::Shellcheck,
		..ToolCommand::default()
	})
}

fn suite(input: &PresetInput<'_>) -> Kind {
	Kind::Command(ToolCommand {
		argv: argv(
			&["cargo", "suite"],
			argument_list(input, &["--workspace"]),
			&["{variant}", "--", "--deny"],
		),
		file_argument: FileArgument::Unused,
		finding_exit_list: vec![101],
		parser: Parser::Cargo,
		warning_fails: true,
		..ToolCommand::default()
	})
}

fn tidy() -> Kind {
	Kind::Format(ToolFormat {
		argv: argv(&["tidy", "{file}"], Vec::new(), &[]),
		stdin: true,
		..ToolFormat::default()
	})
}

fn unit_test(input: &PresetInput<'_>) -> Kind {
	Kind::Test(TestRule {
		argument_list: argument_list(input, &["--workspace"]),
		..TestRule::default()
	})
}

fn web() -> Kind {
	Kind::Command(ToolCommand {
		argv: argv(&["web"], Vec::new(), &[]),
		..ToolCommand::default()
	})
}
