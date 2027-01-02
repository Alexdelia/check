use crate::test_support::sample_load::only_check;
use crate::{Check, is_closed, preset_list};

const OPEN_LIST: [&str; 16] = [
	"actionlint",
	"advisory",
	"biome",
	"clippy",
	"coverage",
	"deny",
	"doctest",
	"machete",
	"nix-build",
	"nix-flake",
	"outdated",
	"rustdoc",
	"test",
	"tombi",
	"tombi-format",
	"ty",
];
const TOOL_LIST: [&str; 16] = [
	"biome-format",
	"deadnix",
	"gitleaks",
	"hadolint",
	"nixfmt",
	"ruff",
	"ruff-format",
	"rustfmt",
	"shellcheck",
	"shfmt",
	"statix",
	"stylua",
	"taplo-format",
	"typos",
	"yamlfmt",
	"yamllint",
];

#[test]
fn every_preset_with_a_program_is_known_to_read_only_what_is_listed_or_not() {
	for preset in preset_list().iter().filter(|known| known.program.is_some()) {
		let name = preset.name;
		let check = Check {
			preset: Some(name.to_owned()),
			..only_check("[check.x]\ncommand = [\"x\"]\n")
		};
		assert_eq!(is_closed(&check), TOOL_LIST.contains(&name), "{name}");
		assert_eq!(is_closed(&check), !OPEN_LIST.contains(&name), "{name}");
	}
}

#[test]
fn own_command_named_like_a_preset_is_not_closed() {
	assert!(!is_closed(&only_check(
		"[check.ruff]\ncommand = [\"ruff\", \"check\"]\n"
	)));
}
