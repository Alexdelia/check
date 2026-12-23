use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use crate::preset::test_support::{Request, argv, found};
use crate::{CacheRule, FileArgument, Kind, PresetUnit, Stage, preset, preset_list};

const COMPILED: [&str; 5] = ["clippy", "coverage", "doctest", "rustdoc", "test"];

fn name_list(selected: impl Fn(&crate::Preset) -> bool) -> Vec<&'static str> {
	let mut name_list: Vec<&str> = preset_list()
		.iter()
		.filter(|preset| selected(preset))
		.map(|preset| preset.name)
		.collect();
	name_list.sort_unstable();
	name_list
}

#[test]
fn catalog_holds_every_preset_once() {
	let wanted = [
		"actionlint",
		"advisory",
		"ascii-only",
		"biome",
		"biome-format",
		"clippy",
		"commit-message",
		"coverage",
		"deadnix",
		"deny",
		"doctest",
		"file-size",
		"final-newline",
		"gitleaks",
		"hadolint",
		"large-file",
		"machete",
		"merge-conflict",
		"nix-build",
		"nix-flake",
		"nixfmt",
		"no-comment",
		"no-lint-suppression",
		"no-node",
		"no-unsafe",
		"outdated",
		"pattern",
		"private-key",
		"ruff",
		"ruff-format",
		"rustdoc",
		"rustfmt",
		"shellcheck",
		"shfmt",
		"statix",
		"stylua",
		"syntax",
		"taplo-format",
		"test",
		"tombi",
		"tombi-format",
		"trailing-space",
		"ty",
		"typos",
		"yamlfmt",
		"yamllint",
	];

	assert_eq!(name_list(|_| true), wanted);
}

#[test]
fn unknown_name_is_no_preset() {
	assert!(preset("shell-check").is_none());
	assert_eq!(
		preset("shellcheck").map(|found| found.name),
		Some("shellcheck")
	);
}

#[test]
fn every_preset_builds_without_option() {
	for preset in preset_list() {
		let built = Request::default().with_required(preset).build(preset.name);

		assert!(built.is_ok(), "{name}: {built:?}", name = preset.name);
	}
}

#[test]
fn argv_starts_with_the_program() {
	for preset in preset_list() {
		let kind = Request::default()
			.with_required(preset)
			.build(preset.name)
			.unwrap();

		let is_policy = matches!(kind, Kind::Policy(_));
		if let Some(list) = argv(kind) {
			assert_eq!(list.first().map(String::as_str), preset.program);
		} else {
			assert_eq!(
				preset.program.is_none(),
				is_policy,
				"{name}",
				name = preset.name
			);
		}
	}
}

#[test]
fn argv_of_every_preset() {
	let mut text = String::new();
	for preset in preset_list() {
		let kind = Request::default()
			.with_required(preset)
			.build(preset.name)
			.unwrap();
		let shown = match kind {
			Kind::Command(command) => {
				let fix = command.fix.map_or_else(String::new, |fix| {
					format!("\n\tfix: {fix}", fix = fix.join(" "))
				});
				format!("{argv}{fix}", argv = command.argv.join(" "))
			}
			Kind::Format(format) => {
				let source = if format.stdin { "< file" } else { "copy" };
				format!("{argv} {source}", argv = format.argv.join(" "))
			}
			Kind::Policy(policy) => format!("{policy:?}"),
			Kind::Test(rule) => format!("{rule:?}"),
		};
		writeln!(text, "{name}: {shown}", name = preset.name).unwrap();
	}

	insta::assert_snapshot!("preset_argv", text);
}

#[test]
fn stage_follows_the_unit() {
	for preset in preset_list() {
		let wanted = match (preset.name, preset.unit) {
			("commit-message", _) => Stage::Message,
			("actionlint" | "ruff", _) | (_, PresetUnit::File) => Stage::Commit,
			(_, PresetUnit::Project) => Stage::Push,
		};

		assert_eq!(preset.stage, wanted, "{name}", name = preset.name);
	}
}

#[test]
fn compiling_presets_share_a_lane_and_take_4_slots() {
	assert_eq!(name_list(|preset| preset.lane == Some("cargo")), COMPILED);
	assert_eq!(name_list(|preset| preset.slot == Some(4)), COMPILED);
	assert_eq!(name_list(|preset| preset.slot.is_some()), COMPILED);
	assert_eq!(name_list(|preset| preset.lane.is_some()), COMPILED);
}

#[test]
fn network_presets_pass_for_a_day() {
	let day = CacheRule::For(Duration::from_hours(24));

	assert_eq!(name_list(|preset| preset.network), ["advisory", "outdated"]);
	assert_eq!(
		name_list(|preset| preset.cache == day),
		["advisory", "outdated"]
	);
}

#[test]
fn verdict_of_nix_is_never_stored_because_it_does_not_see_untracked_files() {
	assert_eq!(
		name_list(|preset| preset.cache == CacheRule::Never),
		["nix-build", "nix-flake"]
	);
}

#[test]
fn exit_codes_of_a_verdict_are_disjoint_and_known() {
	for preset in preset_list() {
		let kind = Request::default()
			.with_required(preset)
			.build(preset.name)
			.unwrap();
		if let Kind::Command(command) = kind {
			assert_eq!(
				command.pass_exit_list,
				[0_i32],
				"{name}",
				name = preset.name
			);
			assert_ne!(command.finding_exit_list, Vec::<i32>::new());
			assert!(!command.finding_exit_list.contains(&0_i32));
			assert_ne!(command.parser, finding::Parser::Raw);
		}
	}
}

#[test]
fn per_file_command_ends_its_options_before_the_files() {
	for preset in preset_list() {
		let kind = Request::default()
			.with_required(preset)
			.argument(&["--given"])
			.build(preset.name)
			.unwrap();
		if let (Kind::Command(command), PresetUnit::File) = (kind, preset.unit) {
			let fix = command.fix.unwrap_or_else(|| command.argv.clone());

			assert_eq!(command.file_argument, FileArgument::Append);
			assert_eq!(command.argv.last().map(String::as_str), Some("--"));
			assert_eq!(fix.last().map(String::as_str), Some("--"));
		}
	}
}

#[test]
fn verdict_that_depends_on_the_neighbours_gets_1_file_per_process() {
	for name in ["gitleaks", "shellcheck", "statix"] {
		assert_eq!(Request::default().command(name).file_limit, Some(1));
	}
	assert_eq!(Request::default().command("typos").file_limit, None);
}

#[test]
fn formatter_that_misjudges_an_excluded_file_on_stdin_gets_copies() {
	let copied = name_list(|preset| {
		matches!(
			Request::default().build(preset.name),
			Ok(Kind::Format(format)) if !format.stdin
		)
	});

	assert_eq!(copied, ["biome-format", "shfmt"]);
	for name in copied {
		let format = Request::default().format(name);

		assert!(format.argv.contains(&"--write".to_owned()));
		assert_eq!(format.argv.last().map(String::as_str), Some("--"));
	}
}

#[test]
fn excluded_shell_script_is_left_alone() {
	assert!(
		Request::default()
			.format("shfmt")
			.argv
			.contains(&"--apply-ignore".to_owned())
	);
}

#[test]
fn warning_fails_when_the_exit_code_hides_it() {
	let hidden: Vec<&str> = name_list(|preset| {
		matches!(
			Request::default().with_required(preset).build(preset.name),
			Ok(Kind::Command(command)) if command.warning_fails
		)
	});

	assert_eq!(
		hidden,
		[
			"clippy", "deadnix", "hadolint", "machete", "rustdoc", "statix"
		]
	);
}

#[test]
fn name_and_environment_are_listed_once() {
	for preset in preset_list() {
		let unique: BTreeSet<_> = preset.env.iter().collect();

		assert_eq!(unique.len(), preset.env.len());
		assert_ne!(preset.description, "");
	}
}

#[test]
fn path_of_a_configuration_file_is_never_taken_from_the_environment() {
	for preset in preset_list() {
		for name in [
			"BIOME_CONFIG_PATH",
			"GITLEAKS_CONFIG",
			"HADOLINT_NOFAIL",
			"TAPLO_CONFIG",
			"TY_CONFIG_FILE",
			"YAMLLINT_CONFIG_FILE",
		] {
			assert!(!preset.env.contains(&name));
		}
	}
}

#[test]
fn lookup_outside_of_the_project_is_named() {
	for preset in preset_list() {
		let home_config_list = match Request::default().with_required(preset).build(preset.name) {
			Ok(Kind::Command(command)) => command.home_config_list,
			Ok(Kind::Format(format)) => format.home_config_list,
			_ => Vec::new(),
		};
		for name in home_config_list {
			let relative = name.strip_prefix("$XDG_CONFIG_HOME/").unwrap_or(&name);

			assert!(!relative.contains('$') && Path::new(relative).is_relative());
		}
	}
	assert!(found("clippy").env.contains(&"RUSTFLAGS"));
	assert!(!found("clippy").env.contains(&"CARGO_*"));
}
