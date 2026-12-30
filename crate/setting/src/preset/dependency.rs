use std::time::Duration;

use finding::Parser;

use crate::preset::cargo::{CARGO_CONFIG, HOME_CONFIG, MANIFEST};
use crate::preset::git_ignore::GIT_HOME_CONFIG;
use crate::preset::license_file::{deny_reach, license_path_list};
use crate::preset::outline::{files, per_project};
use crate::preset::outside_package::outside_list;
use crate::preset::tool_argv::{ToolArgv, owned};
use crate::{CacheRule, Kind, Preset, PresetFile, PresetInput, ToolCommand};

const ADVISORY_EXIT: i32 = 1;
const DENY_CONFIG: &[&str] = &[".deny.toml", "deny.toml"];
const DENY_FILE: PresetFile = files(&[
	"**/.cargo/**",
	".deny.exceptions.toml",
	".deny.toml",
	"COPYING*",
	"Cargo.lock",
	"Cargo.toml",
	"LICENSE*",
	"deny.exceptions.toml",
	"deny.toml",
	"rust-toolchain",
	"rust-toolchain.toml",
]);
const DENY_PLACE: &[&str] = &["/.cargo/deny.toml", "/.deny.toml", "/deny.toml"];
const ENV: &[&str] = &["RUSTUP_TOOLCHAIN"];
const MACHETE_FILE: PresetFile =
	files(&["*.rs", ".gitignore", ".ignore", "Cargo.lock", "Cargo.toml"]);
const OUTDATED_EXIT: i32 = 7;
const OUTDATED_FILE: PresetFile = files(&[
	"**/.cargo/**",
	"Cargo.lock",
	"Cargo.toml",
	"rust-toolchain",
	"rust-toolchain.toml",
]);
const PASS_AGE: Duration = Duration::from_hours(24);
const POLICY_EXIT_LIST: [i32; 7] = [2, 4, 6, 8, 10, 12, 14];

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		config_detect: DENY_CONFIG,
		config_place: DENY_PLACE,
		detect: DENY_CONFIG,
		env: ENV,
		file: DENY_FILE,
		program: Some("cargo-deny"),
		reach: deny_reach,
		..per_project(
			"deny",
			"licenses, bans and sources of Rust dependencies",
			|input| Ok(Kind::Command(deny(input))),
		)
	},
	Preset {
		cache: CacheRule::For(PASS_AGE),
		config_detect: DENY_CONFIG,
		config_place: DENY_PLACE,
		detect: DENY_CONFIG,
		env: ENV,
		file: DENY_FILE,
		network: true,
		program: Some("cargo-deny"),
		reach: deny_reach,
		..per_project(
			"advisory",
			"known vulnerabilities of Rust dependencies",
			|input| Ok(Kind::Command(advisory(input))),
		)
	},
	Preset {
		cache: CacheRule::For(PASS_AGE),
		detect: MANIFEST,
		env: ENV,
		file: OUTDATED_FILE,
		network: true,
		program: Some("cargo-outdated"),
		..per_project(
			"outdated",
			"Rust dependencies are at their latest version",
			|input| Ok(Kind::Command(outdated(input))),
		)
	},
	Preset {
		file: MACHETE_FILE,
		program: Some("cargo-machete"),
		..per_project("machete", "no unused Rust dependency", |input| {
			Ok(Kind::Command(machete(input)))
		})
	},
];

fn advisory(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		finding_exit_list: vec![ADVISORY_EXIT],
		program_list: owned(&["cargo", "git", "rustc"]),
		..cargo_deny(input, &["--locked"], &["advisories"])
	}
}

fn cargo_deny(input: &PresetInput<'_>, access: &[&str], judged: &[&str]) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(input, &["cargo-deny"])
			.with(access)
			.with(&["--format", "json", "--color", "never"])
			.config("--config")
			.argument(&[])
			.with(&["check"])
			.with(judged)
			.done(),
		config_name_list: owned(CARGO_CONFIG),
		config_path_list: license_path_list(input),
		home_config_list: owned(HOME_CONFIG),
		outside_list: outside_list(input),
		parser: Parser::CargoDeny,
		pass_exit_list: vec![0],
		program_list: owned(&["cargo", "rustc"]),
		..ToolCommand::default()
	}
}

fn deny(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		finding_exit_list: POLICY_EXIT_LIST.to_vec(),
		..cargo_deny(
			input,
			&["--locked", "--offline"],
			&["bans", "licenses", "sources"],
		)
	}
}

fn machete(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(input, &["cargo-machete", "--quiet"])
			.argument(&["--skip-target-dir"])
			.done(),
		finding_exit_list: vec![1],
		home_config_list: owned(GIT_HOME_CONFIG),
		parser: Parser::CargoMachete,
		pass_exit_list: vec![0],
		warning_fails: true,
		..ToolCommand::default()
	}
}

fn outdated(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(
			input,
			&[
				"cargo-outdated",
				"outdated",
				"--color",
				"never",
				"--format",
				"json",
				"--exit-code",
				&OUTDATED_EXIT.to_string(),
			],
		)
		.argument(&["--workspace", "--root-deps-only"])
		.done(),
		config_name_list: owned(CARGO_CONFIG),
		finding_exit_list: vec![OUTDATED_EXIT],
		home_config_list: owned(HOME_CONFIG),
		outside_list: outside_list(input),
		parser: Parser::CargoOutdated,
		pass_exit_list: vec![0],
		program_list: owned(&["cargo", "rustc"]),
		rewritten_name_list: owned(&["Cargo.lock"]),
		..ToolCommand::default()
	}
}
