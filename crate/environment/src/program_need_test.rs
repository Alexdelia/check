use policy::Policy;
use setting::{ArgvGroup, CoverageRule, Kind, TestRule, ToolCommand, ToolFormat};

use crate::needed_program_list;
use crate::program_need::ProgramNeed;
use crate::test_support::{Sandbox, of_kind};

fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|text| (*text).to_owned()).collect()
}

fn name_list(kind: Kind) -> Vec<String> {
	needed_program_list(&of_kind(kind))
}

fn need(program: &str) -> ProgramNeed {
	ProgramNeed::of(&of_kind(Kind::Command(ToolCommand {
		argv: owned(&[program]),
		..ToolCommand::default()
	})))
	.unwrap()
}

#[test]
fn command_needs_its_program_and_the_listed_ones_once() {
	assert_eq!(
		name_list(Kind::Command(ToolCommand {
			argv: owned(&["a", "b"]),
			program_list: owned(&["c", "a", "/s/d"]),
			..ToolCommand::default()
		})),
		["a", "c", "/s/d"]
	);
}

#[test]
fn program_of_the_project_is_not_looked_for() {
	for program in ["{root}/dx/run", "./run", "dx/run", "../run"] {
		assert!(need(program).name_list.is_empty(), "{program}");
	}
}

#[test]
fn format_needs_the_program_of_each_of_its_commands() {
	assert_eq!(
		name_list(Kind::Format(ToolFormat {
			argv: owned(&["a", "-"]),
			argv_group_list: vec![ArgvGroup {
				argv: owned(&["b", "x"]),
				..ArgvGroup::default()
			}],
			list_argv: Some(owned(&["c", "--list"])),
			program_list: owned(&["d"]),
			..ToolFormat::default()
		})),
		["a", "b", "c", "d"]
	);
}

#[test]
fn cargo_is_needed_by_a_test_and_with_coverage_its_tool() {
	assert_eq!(
		name_list(Kind::Test(TestRule {
			program_list: owned(&["git"]),
			..TestRule::default()
		})),
		["cargo", "cargo-nextest", "rustc", "git"]
	);
	assert!(
		name_list(Kind::Test(TestRule {
			coverage: Some(CoverageRule {
				function: 1.0,
				line: 1.0,
				region: 1.0,
			}),
			..TestRule::default()
		}))
		.contains(&"cargo-llvm-cov".to_owned())
	);
}

#[test]
fn nix_and_cargo_are_known_by_name() {
	assert!(need("nix").uses_nix());
	assert!(need("nix-build").uses_nix());
	assert!(need("/run/sw/bin/nix").uses_nix());
	assert!(!need("nixfmt").uses_nix());
	assert!(need("cargo-deny").uses_cargo());
	assert!(!need("cargoes").uses_cargo());
}

#[test]
fn policy_sees_nothing() {
	let environment = Sandbox::new().environment(&of_kind(Kind::Policy(Policy::NoNode)));
	assert!(environment.part_map.is_empty());
	assert_eq!(environment.missing_list, Vec::<String>::new());
}
