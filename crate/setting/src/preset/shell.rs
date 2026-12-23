use finding::Parser;

use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolCommand, ToolFormat};

const SHELLCHECK_FILE: PresetFile = PresetFile {
	shebang: &["bash", "dash", "ksh", "sh"],
	..files(&["*.bash", "*.sh"])
};
const SHFMT_FILE: PresetFile = PresetFile {
	shebang: &["bash", "dash", "sh"],
	..files(&["*.bash", "*.sh", ".envrc"])
};

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: SHELLCHECK_FILE.include,
		env: &["SHELLCHECK_OPTS"],
		file: SHELLCHECK_FILE,
		hint: Some(
			"to follow sourced files: `argument = [\"--external-sources\"]` and `input = [\"*.sh\"]` in `check.toml`",
		),
		program: Some("shellcheck"),
		..per_file("shellcheck", "shell script lint", |input| {
			Ok(Kind::Command(shellcheck(input)))
		})
	},
	Preset {
		detect: &["*.bash", "*.sh"],
		file: SHFMT_FILE,
		program: Some("shfmt"),
		..per_file("shfmt", "shell script format", |input| {
			Ok(Kind::Format(shfmt(input)))
		})
	},
];

fn shellcheck(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(input, &["shellcheck", "--format=json1", "--color=never"])
			.config("--rcfile")
			.argument(&[])
			.file_last(),
		config_name_list: owned(&[".shellcheckrc", "shellcheckrc"]),
		config_path_list: config_path_list(input),
		file_limit: Some(1),
		finding_exit_list: vec![1],
		home_config_list: owned(&["$XDG_CONFIG_HOME/shellcheckrc", ".shellcheckrc"]),
		parser: Parser::Shellcheck,
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}

fn shfmt(input: &PresetInput<'_>) -> ToolFormat {
	ToolFormat {
		argv: ToolArgv::new(input, &["shfmt", "--write", "--apply-ignore"])
			.argument(&[])
			.file_last(),
		config_name_list: owned(&[".editorconfig"]),
		..ToolFormat::default()
	}
}
