use finding::Parser;

use crate::preset::extended_config::{Anchor, ExtendRule};
use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::preset::yaml_name::named_list;
use crate::{Kind, Preset, PresetFile, PresetInput, PresetReach, ToolCommand, ToolFormat};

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
	anchor: Anchor::Run,
	name_list: YAMLLINT_CONFIG,
	named: named_by_yamllint,
};
const YAMLLINT_KEY_LIST: &[&str] = &["extends", "ignore-from-file"];
const YAMLLINT_PLACE: &[&str] = &["/.yamllint", "/.yamllint.yaml", "/.yamllint.yml"];

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		config_detect: YAMLLINT_DETECT,
		config_place: YAMLLINT_PLACE,
		detect: YAMLLINT_DETECT,
		file: YAML,
		program: Some("yamllint"),
		reach: yamllint_reach,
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

fn named_by_yamllint(text: &str) -> Vec<String> {
	YAMLLINT_KEY_LIST
		.iter()
		.filter_map(|key| named_list(text, key))
		.flatten()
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

fn yamllint_reach(input: &PresetInput<'_>) -> PresetReach {
	let is_strange = YAMLLINT_EXTEND.whole_list(input).iter().any(|config| {
		YAMLLINT_KEY_LIST
			.iter()
			.any(|key| named_list(&config.text, key).is_none())
	});
	if is_strange {
		PresetReach::every_file()
	} else {
		PresetReach::default()
	}
}
