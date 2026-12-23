use finding::Parser;
use serde::Deserialize;

use crate::preset::nearest_config::NearestConfig;
use crate::preset::option_value::{required, text_list};
use crate::preset::outline::{files, per_file, per_project};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{CacheRule, Kind, Preset, PresetFile, PresetInput, ToolCommand, ToolFormat};

const FLAKE_COMMAND: &[&str] = &["nix", "--extra-experimental-features", "nix-command flakes"];
const NIX: PresetFile = files(&["*.nix"]);
const NIX_ERROR: &str = r"^\s*error: (?P<message>\S.*)$";
const STATIX_CONFIG: &[&str] = &["statix.toml"];

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: NIX.include,
		file: NIX,
		program: Some("deadnix"),
		..per_file("deadnix", "dead code in Nix", |input| {
			Ok(Kind::Command(deadnix(input)))
		})
	},
	Preset {
		detect: NIX.include,
		file: NIX,
		program: Some("statix"),
		..per_file("statix", "Nix lint", statix)
	},
	Preset {
		detect: NIX.include,
		file: NIX,
		program: Some("nixfmt"),
		..per_file("nixfmt", "Nix format", |input| {
			Ok(Kind::Format(nixfmt(input)))
		})
	},
	Preset {
		cache: CacheRule::Never,
		env: &["NIX_CONFIG"],
		option: &["attribute"],
		program: Some("nix"),
		..per_project("nix-build", "flake outputs build", nix_build)
	},
	Preset {
		cache: CacheRule::Never,
		detect: &["/flake.nix"],
		env: &["NIX_CONFIG"],
		program: Some("nix"),
		..per_project("nix-flake", "every flake output evaluates", |input| {
			Ok(Kind::Command(nix_flake(input)))
		})
	},
];

#[derive(Debug, Deserialize, Eq, PartialEq)]
struct StatixConfig {
	disabled: Option<Vec<String>>,
	ignore: Option<Vec<String>>,
}

fn deadnix(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(input, &["deadnix", "--output-format", "json", "--fail"])
			.argument(&[])
			.file_last(),
		finding_exit_list: vec![1],
		parser: Parser::Deadnix,
		pass_exit_list: vec![0],
		warning_fails: true,
		..ToolCommand::default()
	}
}

fn flake_command(argv: Vec<String>) -> ToolCommand {
	ToolCommand {
		argv,
		finding_exit_list: vec![1],
		parser: Parser::Pattern(NIX_ERROR.to_owned()),
		pass_exit_list: vec![0],
		..ToolCommand::default()
	}
}

fn nix_build(input: &PresetInput<'_>) -> Result<Kind, String> {
	let attribute_list = required(
		text_list(input, "attribute")?,
		"attribute",
		"a list of flake outputs such as [\"default\"]",
	)?;
	let installable_list: Vec<String> = attribute_list
		.iter()
		.map(|attribute| format!(".#{attribute}"))
		.collect();
	let mut argv = ToolArgv::new(input, FLAKE_COMMAND)
		.with(&[
			"build",
			"--no-link",
			"--no-update-lock-file",
			"--print-build-logs",
		])
		.argument(&[])
		.done();
	argv.extend(installable_list);
	Ok(Kind::Command(flake_command(argv)))
}

fn nix_flake(input: &PresetInput<'_>) -> ToolCommand {
	flake_command(
		ToolArgv::new(input, FLAKE_COMMAND)
			.with(&["flake", "check", "--no-build", "--no-update-lock-file"])
			.argument(&[])
			.done(),
	)
}

fn nixfmt(input: &PresetInput<'_>) -> ToolFormat {
	ToolFormat {
		argv: ToolArgv::new(input, &["nixfmt", "--filename={file}"])
			.argument(&[])
			.stdin_last(),
		stdin: true,
		..ToolFormat::default()
	}
}

fn statix(input: &PresetInput<'_>) -> Result<Kind, String> {
	NearestConfig::verify::<StatixConfig>(input, STATIX_CONFIG)?;
	let argv = |mode: &[&str]| {
		ToolArgv::new(input, &["statix"])
			.with(mode)
			.config("--config")
			.argument(&[])
			.file_last()
	};
	Ok(Kind::Command(ToolCommand {
		argv: argv(&["check", "--format", "json", "--unrestricted"]),
		config_name_list: owned(STATIX_CONFIG),
		config_path_list: config_path_list(input),
		file_limit: Some(1),
		finding_exit_list: vec![1],
		fix: Some(argv(&["fix", "--unrestricted"])),
		parser: Parser::Statix,
		pass_exit_list: vec![0],
		warning_fails: true,
		..ToolCommand::default()
	}))
}
