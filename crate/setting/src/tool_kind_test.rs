use crate::folder_choice::marked_by;
use crate::test_support::sample_load::{load_repository, only_check};
use crate::{FILE_NAME, Kind};

fn program_list(setting: &str) -> Vec<String> {
	let kind = load_repository(&[(FILE_NAME, setting)])
		.unwrap()
		.check_list
		.remove(0)
		.kind;
	match kind {
		Kind::Command(command) => command.program_list,
		Kind::Format(format) => format.program_list,
		Kind::Test(rule) => rule.program_list,
		Kind::Policy(_) => panic!("a policy runs no program"),
	}
}

#[test]
fn own_program_adds_to_the_ones_of_the_preset() {
	assert_eq!(
		program_list("[check.clippy]\nprogram = [\"mold\", \"rustc\"]\n"),
		["cargo-clippy", "clippy-driver", "rustc", "mold"]
	);
	assert_eq!(program_list("[check.rustfmt]\nprogram = [\"a\"]\n"), ["a"]);
	for name in ["test", "coverage"] {
		assert_eq!(
			program_list(&format!("[check.{name}]\nprogram = [\"git\", \"bash\"]\n")),
			["git", "bash"]
		);
	}
	assert_eq!(
		program_list("[check.x]\ncommand = [\"x\"]\nprogram = [\"a\"]\n"),
		["a"]
	);
}

#[test]
fn marker_may_be_a_path() {
	for (given, kept) in [
		("nix/default.nix", "nix/default.nix"),
		("./nix//default.nix", "nix/default.nix"),
		("package.json", "package.json"),
	] {
		let check = only_check(&format!(
			"[check.x]\ncommand = [\"x\"]\nmarker = \"{given}\"\n"
		));
		assert_eq!(
			check.unit,
			crate::UnitRule::Directory(crate::UnitFolder {
				marker_list: marked_by(kept),
				rule: crate::DirectoryRule::Nearest,
			})
		);
	}
}
