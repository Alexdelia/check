use std::path::Path;

use crate::test_support::sample_load::{only_check, project};
use crate::{Check, FILE_NAME, load};

fn cataloged(text: &str) -> Check {
	load(Path::new(FILE_NAME), &|path| {
		Ok((path == Path::new(FILE_NAME)).then(|| text.to_owned()))
	})
	.unwrap()
	.check_list
	.remove(0)
}

fn reads(check: &Check, path: &str) -> bool {
	check.input.as_ref().unwrap().selects(Path::new(path))
}

#[test]
fn input_of_a_project_preset_adds_to_what_it_reads() {
	let check =
		only_check("[check.suite]\ninput = [\"doc/**\", \"!doc/raw.md\"]\nexclude = [\"b.*\"]\n");
	assert!(reads(&check, "a.rs"));
	assert!(!reads(&check, "a.md"));
	assert!(reads(&check, "doc/a.md"));
	assert!(!reads(&check, "doc/raw.md"));
	assert!(!reads(&check, "doc/b.md"));
	assert!(!reads(&check, "b.rs"));
}

#[test]
fn input_of_a_cargo_preset_keeps_the_sources() {
	let clippy = cataloged("[check.clippy]\ninput = [\"assets/**\"]\n");
	assert!(reads(&clippy, "crate/a/src/lib.rs"));
	assert!(reads(&clippy, "assets/note.md"));
	assert!(!reads(&clippy, "note.md"));
	let deny = cataloged("[check.deny]\ninput = [\"dx/deny.toml\"]\n");
	assert!(reads(&deny, "Cargo.lock"));
	assert!(reads(&deny, "dx/deny.toml"));
}

#[test]
fn input_narrows_a_preset_that_reads_every_file() {
	let web = only_check("[check.web]\ninput = [\"*.nix\"]\n");
	assert!(reads(&web, "a.nix"));
	assert!(!reads(&web, "a.rs"));
	let flake = cataloged("[check.nix-flake]\ninput = [\"*.nix\"]\n");
	assert!(!reads(&flake, "a.rs"));
}

#[test]
fn global_exclude_removes_from_every_part() {
	let project = project(
		"exclude = [\"vendor\", \"!vendor/own\"]\n[check.suite]\ninput = [\"vendor/**\"]\n",
	);
	let input = project.check_list[0].input.as_ref().unwrap();
	for path in ["vendor/a", "vendor/a.md"] {
		assert!(!input.selects(Path::new(path)));
		assert!(input.selects_kept(Path::new(path)));
		assert!(project.exclude.excludes(Path::new(path)));
	}
	assert!(input.selects(Path::new("vendor/own/a.md")));
	assert!(!project.exclude.excludes(Path::new("vendor/own/a.md")));
	assert!(!input.selects_kept(Path::new("a.md")));
}

#[test]
fn global_exclude_asks_for_no_shebang() {
	let project = project("exclude = [\"vendor\"]\npreset = [\"shell-lint\"]\n");
	let file = &project.check_list[0].file;
	assert!(file.needs_shebang(Path::new("run"), true));
	assert!(!file.needs_shebang(Path::new("vendor/run"), true));
}

#[test]
fn text_rule_of_a_preset_stays_with_and_without_own_files() {
	let text = |setting: &str| only_check(setting).file.text;
	assert!(text("preset = [\"newline\"]\n"));
	assert!(text("[check.newline]\nfile = [\"*.txt\"]\n"));
	assert!(!text("preset = [\"shell-lint\"]\n"));
	assert!(!text("[check.shell-lint]\nfile = [\"*.zsh\"]\n"));
	assert!(!text("[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\n"));
}
