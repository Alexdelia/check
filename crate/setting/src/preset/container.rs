use finding::Parser;

use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolCommand};

const CONTAINER: PresetFile = PresetFile {
	exclude: &["*.dockerignore"],
	..files(&[
		"*.Containerfile",
		"*.Dockerfile",
		"*.containerfile",
		"*.dockerfile",
		"Containerfile",
		"Containerfile.*",
		"Dockerfile",
		"Dockerfile.*",
	])
};

const FINDING: &str = concat!(
	r#"^(?:"Error parsing your config file in  ')?(?P<path>\S.*?)"#,
	r"(?:':.*\\n\\n|:(?P<line>[0-9]+)(?::(?P<column>[0-9]+))? ",
	r"(?:(?P<code>[A-Z]+[0-9]+) (?P<severity>error|warning|info|style): )?)",
	r#"(?P<message>.+?)(?:\\n")?\s*$"#,
);

pub(super) const PRESET_LIST: &[Preset] = &[Preset {
	detect: &["*.Dockerfile", "Containerfile", "Dockerfile"],
	env: &[
		"HADOLINT_DISABLE_IGNORE_PRAGMA",
		"HADOLINT_FAILURE_THRESHOLD",
		"HADOLINT_IGNORE",
		"HADOLINT_OVERRIDE_*",
		"HADOLINT_REQUIRE_LABELS",
		"HADOLINT_STRICT_LABELS",
		"HADOLINT_TRUSTED_REGISTRIES",
	],
	file: CONTAINER,
	hint: Some(
		"a warning under the `failure-threshold` of hadolint fails too, unless `warning_fails = false`",
	),
	program: Some("hadolint"),
	..per_file("hadolint", "container image recipe lint", |input| {
		Ok(Kind::Command(hadolint(input)))
	})
}];

fn hadolint(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(input, &["hadolint", "--no-color", "--format", "tty"])
			.config("--config")
			.argument(&[])
			.file_last(),
		config_name_list: owned(&[".hadolint.yaml", ".hadolint.yml"]),
		config_path_list: config_path_list(input),
		finding_exit_list: vec![1],
		home_config_list: owned(&[
			"$XDG_CONFIG_HOME/hadolint.yaml",
			"$XDG_CONFIG_HOME/hadolint.yml",
			".hadolint.yaml",
			".hadolint.yml",
			".hadolint/config.yaml",
			".hadolint/config.yml",
			".hadolint/hadolint.yaml",
			".hadolint/hadolint.yml",
		]),
		parser: Parser::Pattern(FINDING.to_owned()),
		pass_exit_list: vec![0],
		warning_fails: true,
		..ToolCommand::default()
	}
}
