use finding::Parser;

use crate::preset::outline::{files, per_file, per_project};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, Stage, ToolCommand, ToolFormat};

const PYTHON: PresetFile = PresetFile {
	shebang: &["python", "python3"],
	..files(&["*.ipynb", "*.py", "*.pyi"])
};
const RUFF_CONFIG: &[&str] = &[".ruff.toml", "pyproject.toml", "ruff.toml"];
const RUFF_FILE: PresetFile = PresetFile {
	include: &[
		"*.ipynb",
		"*.md",
		"*.py",
		"*.pyi",
		".gitignore",
		".ignore",
		".ruff.toml",
		"pyproject.toml",
		"ruff.toml",
	],
	text: false,
	..PYTHON
};
const RUFF_HOME_CONFIG: &[&str] = &[
	"$XDG_CONFIG_HOME/ruff/.ruff.toml",
	"$XDG_CONFIG_HOME/ruff/pyproject.toml",
	"$XDG_CONFIG_HOME/ruff/ruff.toml",
];
const TY_FILE: PresetFile = PresetFile {
	text: false,
	..files(&[
		"*.ipynb",
		"*.py",
		"*.pyi",
		".python-version",
		"poetry.lock",
		"py.typed",
		"pyproject.toml",
		"requirements*.txt",
		"ty.toml",
		"uv.lock",
	])
};

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: PYTHON.include,
		file: RUFF_FILE,
		hint: Some(
			"ruff finds its files itself: in `ruff.toml`, `extend-include` names a script without extension, `extend-exclude` a file excluded in `check.toml`",
		),
		program: Some("ruff"),
		stage: Stage::Commit,
		..per_project("ruff", "Python lint", |input| {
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
		env: &["CONDA_PREFIX", "PYTHONPATH", "VIRTUAL_ENV"],
		file: TY_FILE,
		program: Some("ty"),
		..per_project("ty", "Python types", |input| Ok(Kind::Command(ty(input))))
	},
];

fn ruff(input: &PresetInput<'_>) -> ToolCommand {
	let argv = |mode: &[&str]| {
		ToolArgv::new(input, &["ruff", "check", "--no-cache", "--force-exclude"])
			.with(mode)
			.config("--config")
			.argument(&[])
			.done()
	};
	ToolCommand {
		argv: argv(&["--output-format", "json"]),
		config_name_list: owned(RUFF_CONFIG),
		config_path_list: config_path_list(input),
		finding_exit_list: vec![1],
		fix: Some(argv(&["--fix"])),
		home_config_list: owned(RUFF_HOME_CONFIG),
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
		config_path_list: config_path_list(input),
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
		home_config_list: owned(&["$XDG_CONFIG_HOME/ty/ty.toml"]),
		parser: Parser::Sarif,
		pass_exit_list: vec![0],
		program_list: owned(&["python3"]),
		..ToolCommand::default()
	}
}
