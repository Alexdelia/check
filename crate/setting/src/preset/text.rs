use std::path::PathBuf;

use finding::Parser;

use crate::preset::nearest_config::NearestConfig;
use crate::preset::outline::per_file;
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned, rooted};
use crate::{Kind, Preset, PresetInput, ToolCommand};

const GITLEAKS_CONFIG: &str = ".gitleaks.toml";
const GITLEAKS_FOUND_EXIT: i32 = 7;
const GITLEAKS_IGNORE: &str = ".gitleaksignore";
const TYPOS_CONFIG: &[&str] = &[
	".typos.toml",
	"Cargo.toml",
	"_typos.toml",
	"pyproject.toml",
	"typos.toml",
];

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: &["**"],
		hint: Some("accept a word with `[default.extend-words]` in `typos.toml`"),
		program: Some("typos"),
		..per_file("typos", "spelling", |input| Ok(Kind::Command(typos(input))))
	},
	Preset {
		detect: &[GITLEAKS_CONFIG, GITLEAKS_IGNORE],
		env: &["GITLEAKS_CONFIG_TOML"],
		hint: Some(
			"revoke a real secret; accept a false one with `gitleaks:allow` on its line or its fingerprint in `.gitleaksignore`",
		),
		program: Some("gitleaks"),
		..per_file("gitleaks", "no secret", |input| {
			Ok(Kind::Command(gitleaks(input)))
		})
	},
];

fn gitleaks(input: &PresetInput<'_>) -> ToolCommand {
	let config = gitleaks_config(input);
	ToolCommand {
		argv: ToolArgv::new(
			input,
			&[
				"gitleaks",
				"dir",
				"--no-banner",
				"--no-color",
				"--log-level",
				"error",
				"--redact=100",
				"--report-format",
				"json",
				"--report-path",
				"-",
				"--exit-code",
				&GITLEAKS_FOUND_EXIT.to_string(),
			],
		)
		.option("--config", config.as_deref().map(rooted))
		.argument(&[])
		.file_last(),
		config_name_list: owned(&[GITLEAKS_CONFIG, GITLEAKS_IGNORE]),
		config_path_list: config.into_iter().collect(),
		file_limit: Some(1),
		finding_exit_list: vec![GITLEAKS_FOUND_EXIT],
		parser: Parser::Gitleaks,
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}

fn gitleaks_config(input: &PresetInput<'_>) -> Option<PathBuf> {
	input
		.config
		.map(PathBuf::from)
		.or_else(|| NearestConfig::find(input, &[GITLEAKS_CONFIG]).map(|config| config.path))
}

fn typos(input: &PresetInput<'_>) -> ToolCommand {
	let argv = |mode: &[&str]| {
		ToolArgv::new(input, &["typos"])
			.with(mode)
			.with(&["--force-exclude"])
			.config("--config")
			.argument(&[])
			.file_last()
	};
	ToolCommand {
		argv: argv(&["--format", "json"]),
		config_name_list: owned(TYPOS_CONFIG),
		config_path_list: config_path_list(input),
		finding_exit_list: vec![2],
		fix: Some(argv(&["--write-changes"])),
		parser: Parser::Typos,
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}
