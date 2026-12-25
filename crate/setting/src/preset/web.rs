use finding::Parser;

use crate::preset::biome_extend::extended_name_list;
use crate::preset::biome_reach::{format_reach, lint_reach};
use crate::preset::extended_config::{Anchor, ExtendRule};
use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolCommand, ToolFormat};

const CONFIG: &[&str] = &[
	".biome.json",
	".biome.jsonc",
	".editorconfig",
	".gitignore",
	".ignore",
	"biome.json",
	"biome.jsonc",
	"package.json",
	"tsconfig.json",
	"turbo.json",
	"turbo.jsonc",
];
const DETECT: &[&str] = &[".biome.json", ".biome.jsonc", "biome.json", "biome.jsonc"];
pub(super) const EXTEND: ExtendRule = ExtendRule {
	anchor: Anchor::Chain,
	name_list: DETECT,
	named: extended_name_list,
};
const HOME_CONFIG: &[&str] = &[
	"$XDG_CONFIG_HOME/biome/.biome.json",
	"$XDG_CONFIG_HOME/biome/.biome.jsonc",
	"$XDG_CONFIG_HOME/biome/biome.json",
	"$XDG_CONFIG_HOME/biome/biome.jsonc",
];
const WEB: PresetFile = files(&[
	"*.astro",
	"*.cjs",
	"*.code-workspace",
	"*.css",
	"*.cts",
	"*.gql",
	"*.graphql",
	"*.grit",
	"*.html",
	"*.js",
	"*.json",
	"*.jsonc",
	"*.jsx",
	"*.mjs",
	"*.mts",
	"*.scss",
	"*.svelte",
	"*.ts",
	"*.tsx",
	"*.vue",
	"*.webmanifest",
]);

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: DETECT,
		file: WEB,
		program: Some("biome"),
		reach: lint_reach,
		..per_file(
			"biome",
			"TypeScript, JavaScript, JSON and CSS lint, format and import order",
			|input| Ok(Kind::Command(biome(input))),
		)
	},
	Preset {
		file: WEB,
		hint: Some("the preset `biome` judges the format too, list 1 of them"),
		program: Some("biome"),
		reach: format_reach,
		..per_file(
			"biome-format",
			"TypeScript, JavaScript, JSON and CSS format",
			|input| Ok(Kind::Format(biome_format(input))),
		)
	},
];

fn biome(input: &PresetInput<'_>) -> ToolCommand {
	let argv = |mode: &[&str]| {
		ToolArgv::new(
			input,
			&["biome", "check", "--colors=off", "--no-errors-on-unmatched"],
		)
		.with(mode)
		.config("--config-path")
		.argument(&[])
		.file_last()
	};
	ToolCommand {
		argv: argv(&["--reporter=sarif", "--max-diagnostics=none"]),
		config_name_list: owned(CONFIG),
		config_path_list: EXTEND.path_list(input),
		finding_exit_list: vec![1],
		fix: Some(argv(&["--write"])),
		home_config_list: owned(HOME_CONFIG),
		parser: Parser::Biome,
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}

fn biome_format(input: &PresetInput<'_>) -> ToolFormat {
	ToolFormat {
		argv: ToolArgv::new(
			input,
			&[
				"biome",
				"format",
				"--write",
				"--colors=off",
				"--no-errors-on-unmatched",
			],
		)
		.config("--config-path")
		.argument(&[])
		.file_last(),
		config_name_list: owned(CONFIG),
		config_path_list: EXTEND.path_list(input),
		home_config_list: owned(HOME_CONFIG),
		..ToolFormat::default()
	}
}
