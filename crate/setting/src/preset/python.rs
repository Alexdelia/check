use finding::Parser;
use toml::{Table, Value};

use crate::preset::extended_config::{Anchor, ExtendRule};
use crate::preset::git_ignore::GIT_HOME_CONFIG;
use crate::preset::outline::{files, per_file, per_project};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolCommand, ToolFormat};

const PACKAGE_ENV: &[&str] = &["CONDA_PREFIX", "PYTHONPATH", "VIRTUAL_ENV"];
const PYTHON: PresetFile = PresetFile {
	shebang: &["python", "python3"],
	..files(&["*.ipynb", "*.py", "*.pyi", "*.pyw"])
};
const RUFF_CONFIG: &[&str] = &[".ruff.toml", "pyproject.toml", "ruff.toml"];
const RUFF_EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::Config,
	name_list: RUFF_CONFIG,
	named: extended_by_ruff,
};
const RUFF_FILE: PresetFile = PresetFile {
	include: &["*.ipynb", "*.py", "*.pyi", "*.pyw", "pyproject.toml"],
	..PYTHON
};
const RUFF_HOME_CONFIG: &[&str] = &[
	"$XDG_CONFIG_HOME/ruff/.ruff.toml",
	"$XDG_CONFIG_HOME/ruff/pyproject.toml",
	"$XDG_CONFIG_HOME/ruff/ruff.toml",
];
const RUFF_LISTING: &[&str] = &["**"];
const TY_FILE: PresetFile = files(&[
	"*.ipynb",
	"*.py",
	"*.pyi",
	"*.pyw",
	".gitignore",
	".ignore",
	".python-version",
	"poetry.lock",
	"py.typed",
	"pyproject.toml",
	"requirements*.txt",
	"ty.toml",
	"uv.lock",
]);

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: PYTHON.include,
		file: RUFF_FILE,
		program: Some("ruff"),
		..per_file("ruff", "Python lint", |input| {
			Ok(Kind::Command(ruff(input)))
		})
	},
	Preset {
		detect: PYTHON.include,
		file: PYTHON,
		program: Some("ruff"),
		..per_file("ruff-format", "Python format", |input| {
			Ok(Kind::Format(ruff_format(input)))
		})
	},
	Preset {
		detect: PYTHON.include,
		env: PACKAGE_ENV,
		file: TY_FILE,
		hint: Some(
			"packages are read from the first `python3` of the dev shell: a missing import is one it does not have",
		),
		program: Some("ty"),
		..per_project("ty", "Python types", |input| Ok(Kind::Command(ty(input))))
	},
];

fn extended_by_ruff(text: &str) -> Vec<String> {
	let Ok(config) = text.parse::<Table>() else {
		return Vec::new();
	};
	let shared = config.get("tool").and_then(|tool| tool.get("ruff"));
	[
		config.get("extend"),
		shared.and_then(|ruff| ruff.get("extend")),
	]
	.into_iter()
	.flatten()
	.filter_map(Value::as_str)
	.map(str::to_owned)
	.collect()
}

fn ruff(input: &PresetInput<'_>) -> ToolCommand {
	let argv = |mode: &[&str]| {
		ToolArgv::new(input, &["ruff", "check", "--no-cache", "--force-exclude"])
			.with(mode)
			.config("--config")
			.argument(&[])
			.file_last()
	};
	ToolCommand {
		argv: argv(&["--no-fix", "--no-fix-only", "--output-format", "json"]),
		config_name_list: owned(RUFF_CONFIG),
		config_path_list: RUFF_EXTEND.path_list(input),
		finding_exit_list: vec![1],
		fix: Some(argv(&["--fix"])),
		home_config_list: owned(RUFF_HOME_CONFIG),
		listing: owned(RUFF_LISTING),
		parser: Parser::Ruff,
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}

fn ruff_format(input: &PresetInput<'_>) -> ToolFormat {
	ToolFormat {
		argv: ToolArgv::new(
			input,
			&[
				"ruff",
				"format",
				"--no-cache",
				"--force-exclude",
				"--stdin-filename={root}/{file}",
			],
		)
		.config("--config")
		.argument(&[])
		.stdin_last(),
		config_name_list: owned(RUFF_CONFIG),
		config_path_list: RUFF_EXTEND.path_list(input),
		home_config_list: owned(RUFF_HOME_CONFIG),
		stdin: true,
		..ToolFormat::default()
	}
}

fn ty(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(
			input,
			&[
				"ty",
				"check",
				"--no-progress",
				"--color",
				"never",
				"--output-format",
				"sarif",
			],
		)
		.config("--config-file")
		.argument(&[])
		.done(),
		config_path_list: config_path_list(input),
		finding_exit_list: vec![1],
		home_config_list: owned(&[GIT_HOME_CONFIG, &["$XDG_CONFIG_HOME/ty/ty.toml"]].concat()),
		package_env: owned(PACKAGE_ENV),
		parser: Parser::Sarif,
		pass_exit_list: vec![0],
		program_list: owned(&["python3"]),
		..ToolCommand::default()
	}
}
