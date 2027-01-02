use std::path::Path;

use crate::Check;
use crate::test_support::sample_load::only_check;

fn check(line: &str) -> Check {
	only_check(&format!("[check.x]\ncommand = [\"x\"]\n{line}\n"))
}

fn of_file_preset(line: &str) -> Check {
	only_check(&format!("[check.shell-lint]\n{line}\n"))
}

#[test]
fn last_pattern_of_file_that_matches_decides() {
	for (list, path, expected) in [
		("\"!raw.sh\", \"*.sh\"", "raw.sh", true),
		("\"*.sh\", \"!raw.sh\"", "raw.sh", false),
		("\"*.sh\", \"!old/\", \"old/kept.sh\"", "old/kept.sh", true),
		("\"*.sh\", \"!old/\", \"old/kept.sh\"", "old/a.sh", false),
	] {
		let found = check(&format!("file = [{list}]\ninput = []"));
		assert_eq!(found.file.selects(Path::new(path)), expected, "{list}");
		let is_taken = found
			.exclude_list
			.iter()
			.any(|exclude| exclude.excludes(Path::new(path)));
		assert_eq!(is_taken, !expected, "{list}");
	}
}

#[test]
fn last_pattern_of_exclude_that_matches_decides() {
	for (list, path, expected) in [
		("\"old/\", \"!old/kept.sh\"", "old/kept.sh", true),
		("\"!old/kept.sh\", \"old/\"", "old/kept.sh", false),
		("\"old/\", \"!old/a/\", \"old/a/b.sh\"", "old/a/b.sh", false),
	] {
		let found = check(&format!("file = [\"**\"]\ninput = []\nexclude = [{list}]"));
		assert_eq!(found.file.selects(Path::new(path)), expected, "{list}");
	}
}

#[test]
fn last_pattern_of_input_that_matches_decides() {
	for (list, path, expected) in [
		("\"!**\", \"rule.toml\"", "a/rule.toml", true),
		("\"!**\", \"rule.toml\"", "README.md", false),
		("\"**\", \"!log/\"", "README.md", true),
		("\"**\", \"!log/\"", "log/a", false),
		("\"!gen/\", \"*.py\"", "gen/a.py", true),
		("\"!gen/\", \"*.py\"", "gen/a.txt", false),
		("\"*.py\", \"!gen/\"", "gen/a.py", false),
	] {
		let file = Path::new(path);
		let recorded = check(&format!("input = [{list}]"));
		assert_eq!(
			recorded.input.as_ref().unwrap().selects(file),
			expected,
			"{list}"
		);
		assert_eq!(
			recorded.left_out.takes_from_project(file, false),
			!expected,
			"{list}"
		);
		for other in [
			check(&format!("marker = \"m\"\ninput = [{list}]")),
			check(&format!("file = [\"*.c\"]\ninput = [{list}]")),
			of_file_preset(&format!("input = [{list}]")),
		] {
			assert_eq!(other.input.unwrap().selects(file), expected, "{list}");
		}
	}
}

#[test]
fn pattern_of_a_preset_comes_before_every_one_of_the_user() {
	let found = only_check("[check.suite]\ninput = [\"!old/\", \"old/a.md\"]\n");
	let is_read = |path: &str| found.input.as_ref().unwrap().selects(Path::new(path));
	assert!(is_read("src/a.rs") && is_read("old/a.md"));
	assert!(!is_read("old/a.rs") && !is_read("b.md"));
}

#[test]
fn wildcard_spares_what_the_command_names() {
	for (list, expected) in [
		("\"!**\"", false),
		("\"!**\", \"rule.toml\"", false),
		("\"!tool/*.sh\"", false),
		("\"!walk.sh\"", true),
		("\"!tool/\"", true),
		("\"!{walk,run}.sh\"", true),
		("\"!walk.sh\", \"**\"", false),
		("\"**\", \"!tool/walk.sh\", \"!**\"", true),
	] {
		let left_out = check(&format!("input = [{list}]")).left_out;
		let is_taken = left_out.takes_from_project(Path::new("tool/walk.sh"), true);
		assert_eq!(is_taken, expected, "{list}");
	}
	let of_home = check("input = [\"!~/.tool/**\"]").left_out;
	let program = Path::new(".tool/bin/walk");
	assert!(of_home.takes_from_home(program, false));
	assert!(!of_home.takes_from_home(program, true));
}
