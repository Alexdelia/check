use finding::Parser;

use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolCommand, ToolFormat};

const YAML: PresetFile = files(&["*.yaml", "*.yml"]);
const YAMLFMT_CONFIG: &[&str] = &[
	".yamlfmt",
	".yamlfmt.yaml",
	".yamlfmt.yml",
	"yamlfmt.yaml",
	"yamlfmt.yml",
];
const YAMLLINT_CONFIG: &[&str] = &[".yamllint", ".yamllint.yaml", ".yamllint.yml"];

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: YAMLLINT_CONFIG,
		file: YAML,
		program: Some("yamllint"),
		..per_file("yamllint", "YAML lint", |input| {
			Ok(Kind::Command(yamllint(input)))
		})
	},
	Preset {
		detect: YAMLFMT_CONFIG,
		file: YAML,
		hint: Some("a file excluded in `.yamlfmt` must be excluded in `check.toml` too"),
		program: Some("yamlfmt"),
		..per_file("yamlfmt", "YAML format", |input| {
			Ok(Kind::Format(yamlfmt(input)))
		})
	},
];

fn yamlfmt(input: &PresetInput<'_>) -> ToolFormat {
	ToolFormat {
		argv: ToolArgv::new(input, &["yamlfmt", "-in"])
			.config("-conf")
			.argument(&[])
			.done(),
		config_name_list: owned(YAMLFMT_CONFIG),
		config_path_list: config_path_list(input),
		home_config_list: YAMLFMT_CONFIG
			.iter()
			.map(|name| format!("$XDG_CONFIG_HOME/yamlfmt/{name}"))
			.collect(),
		stdin: true,
		..ToolFormat::default()
	}
}

fn yamllint(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(input, &["yamllint", "--format", "parsable"])
			.config("--config-file")
			.argument(&[])
			.file_last(),
		config_name_list: owned(YAMLLINT_CONFIG),
		config_path_list: config_path_list(input),
		finding_exit_list: vec![1, 2],
		home_config_list: owned(&["$XDG_CONFIG_HOME/yamllint/config"]),
		parser: Parser::Gcc,
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}
