use finding::Parser;

use crate::preset::extended_config::{Anchor, ExtendRule};
use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolCommand, ToolFormat};

const EXTEND_KEY: &str = "extends";
const YAML: PresetFile = files(&["*.yaml", "*.yml"]);
const YAMLFMT_CONFIG: &[&str] = &[
	".yamlfmt",
	".yamlfmt.yaml",
	".yamlfmt.yml",
	"yamlfmt.yaml",
	"yamlfmt.yml",
];
const YAMLFMT_PLACE: &[&str] = &[
	"/.yamlfmt",
	"/.yamlfmt.yaml",
	"/.yamlfmt.yml",
	"/yamlfmt.yaml",
	"/yamlfmt.yml",
];
const YAMLLINT_CONFIG: &[&str] = &[".yamllint", ".yamllint.yaml", ".yamllint.yml"];
const YAMLLINT_DETECT: &[&str] = &[
	".yamllint",
	".yamllint.yaml",
	".yamllint.yml",
	"yamllint.yaml",
	"yamllint.yml",
];
const YAMLLINT_EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::RunFolder,
	name_list: YAMLLINT_CONFIG,
	named: extended_by_yamllint,
};
const YAMLLINT_PLACE: &[&str] = &["/.yamllint", "/.yamllint.yaml", "/.yamllint.yml"];

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		config_detect: YAMLLINT_DETECT,
		config_place: YAMLLINT_PLACE,
		detect: YAMLLINT_DETECT,
		file: YAML,
		program: Some("yamllint"),
		..per_file("yamllint", "YAML lint", |input| {
			Ok(Kind::Command(yamllint(input)))
		})
	},
	Preset {
		config_detect: YAMLFMT_CONFIG,
		config_place: YAMLFMT_PLACE,
		detect: YAMLFMT_CONFIG,
		file: YAML,
		hint: Some("a file excluded in `.yamlfmt` must be excluded in `check.toml` too"),
		program: Some("yamlfmt"),
		..per_file("yamlfmt", "YAML format", |input| {
			Ok(Kind::Format(yamlfmt(input)))
		})
	},
];

fn extended_by_yamllint(text: &str) -> Vec<String> {
	text.split(EXTEND_KEY)
		.skip(1)
		.filter_map(|rest| rest.trim_start_matches(['"', '\'', ' ']).strip_prefix(':'))
		.filter_map(|value| value.split(['\n', ',', '}', '#']).next())
		.map(|value| value.trim().trim_matches(['"', '\'']).to_owned())
		.filter(|value| !value.is_empty())
		.collect()
}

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
		argv: ToolArgv::new(input, &["yamllint", "--format", "parsable", "--strict"])
			.config("--config-file")
			.argument(&[])
			.file_last(),
		config_name_list: owned(YAMLLINT_CONFIG),
		config_path_list: YAMLLINT_EXTEND.path_list(input),
		finding_exit_list: vec![1, 2],
		home_config_list: owned(&["$XDG_CONFIG_HOME/yamllint/config"]),
		parser: Parser::Gcc,
		pass_exit_list: vec![0],
		warning_fails: true,
		..ToolCommand::default()
	}
}
