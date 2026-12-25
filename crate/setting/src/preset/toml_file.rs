use finding::Parser;

use crate::preset::nearest_config::NearestConfig;
use crate::preset::outline::{files, per_file};
use crate::preset::taplo_config::TaploConfig;
use crate::preset::tombi_schema::{TOMBI_CONFIG, format_reach, lint_reach, schema_path_list};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolCommand, ToolFormat};

const TAPLO_CONFIG: &[&str] = &[".taplo.toml", "taplo.toml"];
const TOMBI_DETECT: &[&str] = &[".tombi.toml", "tombi.toml"];
const TOMBI_HOME_CONFIG: &[&str] = &[
	"$XDG_CONFIG_HOME/tombi/config.toml",
	"$XDG_CONFIG_HOME/tombi/tombi.toml",
];
const TOML: PresetFile = files(&["*.toml"]);

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: TOMBI_DETECT,
		file: TOML,
		program: Some("tombi"),
		reach: lint_reach,
		..per_file("tombi", "TOML lint", |input| {
			Ok(Kind::Command(tombi(input)))
		})
	},
	Preset {
		detect: TOMBI_DETECT,
		file: TOML,
		hint: Some("a file excluded in `tombi.toml` must be excluded in `check.toml` too"),
		program: Some("tombi"),
		reach: format_reach,
		..per_file("tombi-format", "TOML format by tombi", |input| {
			Ok(Kind::Format(tombi_format(input)))
		})
	},
	Preset {
		detect: TAPLO_CONFIG,
		file: TOML,
		hint: Some("a file excluded in `taplo.toml` must be excluded in `check.toml` too"),
		program: Some("taplo"),
		..per_file("taplo-format", "TOML format by taplo", taplo_format)
	},
];

fn taplo_format(input: &PresetInput<'_>) -> Result<Kind, String> {
	NearestConfig::verify::<TaploConfig>(input, TAPLO_CONFIG)?;
	Ok(Kind::Format(ToolFormat {
		argv: ToolArgv::new(
			input,
			&[
				"taplo",
				"format",
				"--colors",
				"never",
				"--stdin-filepath={file}",
			],
		)
		.config("--config")
		.argument(&[])
		.stdin_last(),
		config_name_list: owned(TAPLO_CONFIG),
		config_path_list: config_path_list(input),
		stdin: true,
		..ToolFormat::default()
	}))
}

fn tombi(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(
			input,
			&[
				"tombi",
				"lint",
				"--offline",
				"--no-cache",
				"--quiet",
				"--diagnostics-format",
				"sarif",
				"--diagnostics-file",
				"/dev/stdout",
			],
		)
		.argument(&[])
		.file_last(),
		config_name_list: owned(TOMBI_CONFIG),
		config_path_list: schema_path_list(input),
		finding_exit_list: vec![1],
		home_config_list: owned(TOMBI_HOME_CONFIG),
		listing: owned(&["**"]),
		parser: Parser::Sarif,
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}

fn tombi_format(input: &PresetInput<'_>) -> ToolFormat {
	ToolFormat {
		argv: ToolArgv::new(
			input,
			&[
				"tombi",
				"format",
				"--offline",
				"--no-cache",
				"--quiet",
				"--stdin-filename={file}",
			],
		)
		.argument(&[])
		.stdin_last(),
		config_name_list: owned(TOMBI_CONFIG),
		config_path_list: schema_path_list(input),
		home_config_list: owned(TOMBI_HOME_CONFIG),
		stdin: true,
		..ToolFormat::default()
	}
}
