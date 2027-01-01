use std::path::Path;

use crate::test_support::sample_load::{load_repository, only_check, project};
use crate::{Check, FILE_NAME, load};

const DOCUMENTED: [(&str, &str); 7] = [
	("README.md", ""),
	("Cargo.toml", "[package]\nname = \"a\"\n"),
	(
		"src/lib.rs",
		"#![doc = include_str!(\"../doc/guide.md\")]\n",
	),
	("doc/guide.md", ""),
	("doc/other.md", ""),
	("LICENSE", ""),
	("NOTE.md", ""),
];

fn cataloged(text: &str) -> Check {
	load(Path::new(FILE_NAME), &|path| {
		Ok((path == Path::new(FILE_NAME)).then(|| text.to_owned()))
	})
	.unwrap()
	.check_list
	.remove(0)
}

fn listed(setting: &str) -> Check {
	listed_with(setting, &[])
}

fn listed_with(setting: &str, added_list: &[(&str, &str)]) -> Check {
	let file_list = [DOCUMENTED.as_slice(), &[(FILE_NAME, setting)], added_list].concat();
	load_repository(&file_list).unwrap().check_list.remove(0)
}

fn reads(check: &Check, path: &str) -> bool {
	check.input.as_ref().unwrap().selects(Path::new(path))
}

#[test]
fn input_of_a_project_preset_adds_to_what_it_reads() {
	let check = only_check("[check.suite]\ninput = [\"doc/**\", \"!doc/raw.md\", \"!b.*\"]\n");
	assert!(reads(&check, "a.rs"));
	assert!(!reads(&check, "a.md"));
	assert!(reads(&check, "doc/a.md"));
	assert!(!reads(&check, "doc/raw.md"));
	assert!(!reads(&check, "doc/b.md"));
	assert!(!reads(&check, "b.rs"));
}

#[test]
fn negated_input_of_a_project_preset_takes_away_alone() {
	let check = listed("[check.clippy]\ninput = [\"!vendor/**\"]\n");
	assert!(reads(&check, "src/lib.rs"));
	assert!(!reads(&check, "vendor/a/src/lib.rs"));
	let deny = cataloged("[check.deny]\ninput = [\"!vendor/**\"]\n");
	assert!(reads(&deny, "Cargo.toml"));
	assert!(!reads(&deny, "vendor/Cargo.toml"));
}

#[test]
fn input_of_a_cargo_preset_keeps_the_sources() {
	let clippy = listed("[check.clippy]\ninput = [\"assets/**\"]\n");
	assert!(reads(&clippy, "crate/a/src/lib.rs"));
	assert!(reads(&clippy, "assets/note.md"));
	assert!(!reads(&clippy, "NOTE.md"));
	let deny = cataloged("[check.deny]\ninput = [\"dx/deny.toml\"]\n");
	assert!(reads(&deny, "Cargo.lock"));
	assert!(reads(&deny, "dx/deny.toml"));
}

#[test]
fn document_named_by_a_source_is_read() {
	let clippy = listed("[check.clippy]\n");
	assert!(reads(&clippy, "doc/guide.md"));
	for path in ["doc/other.md", "LICENSE", "NOTE.md", "README.md"] {
		assert!(!reads(&clippy, path), "{path}");
	}
	let without = listed("[check.clippy]\ninput = [\"!/doc/guide.md\"]\n");
	assert!(!reads(&without, "doc/guide.md"));
}

#[test]
fn every_document_is_read_when_the_sources_are_unknown() {
	let clippy = cataloged("[check.clippy]\n");
	assert!(reads(&clippy, "NOTE.md"));
	assert!(reads(&clippy, "doc/guide.md"));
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
fn global_exclude_concerns_only_the_files_given_to_a_check() {
	let project = project(concat!(
		"exclude = [\"vendor\", \"!vendor/own\"]\n",
		"[check.suite]\n",
		"[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\ninput = [\"vendor/**\"]\n",
	));
	let of_name = |name: &str| {
		project
			.check_list
			.iter()
			.find(|check| check.name == name)
			.unwrap()
	};
	let given = of_name("x");
	assert!(reads(of_name("suite"), "vendor/a.rs"));
	assert!(reads(given, "vendor/a.rs"));
	assert!(!given.file.selects(Path::new("vendor/a.rs")));
	assert!(given.file.selects_kept(Path::new("vendor/a.rs")));
	assert!(given.file.selects(Path::new("vendor/own/a.rs")));
	assert!(project.exclude.excludes(Path::new("vendor/a.rs")));
	assert!(!project.exclude.excludes(Path::new("vendor/own/a.rs")));
}

#[test]
fn own_exclude_takes_nothing_away_from_the_input() {
	let given = only_check(concat!(
		"[check.x]\ncommand = [\"x\"]\nfile = [\"*.sh\"]\n",
		"input = [\"lib/**\"]\nexclude = [\"raw\"]\n",
	));
	assert!(!given.file.selects(Path::new("raw/a.sh")));
	assert!(reads(&given, "lib/raw/a"));
	let whole = only_check("[check.x]\ncommand = [\"x\"]\nexclude = [\"raw\"]\n");
	assert!(reads(&whole, "raw/a"));
	let shellcheck = listed("[check.shellcheck]\nexclude = [\"lib/\"]\n");
	assert!(!shellcheck.file.selects(Path::new("lib/a.sh")));
	let sourced = listed_with(
		"[check.shellcheck]\nargument = [\"-x\"]\nexclude = [\"lib/\"]\n",
		&[("lib/a.sh", "")],
	);
	assert!(reads(&sourced, "lib/a.sh"));
	let negated = listed_with(
		"[check.shellcheck]\nargument = [\"-x\"]\nfile = [\"*.sh\", \"!lib/\"]\n",
		&[("lib/a.sh", "")],
	);
	assert!(!negated.file.selects(Path::new("lib/a.sh")));
	assert!(reads(&negated, "lib/a.sh"));
}

#[test]
fn negated_input_alone_takes_away_from_everything_that_counts() {
	let both = only_check(
		"[check.x]\ncommand = [\"x\"]\nfile = [\"*.sh\"]\ninput = [\"lib/\", \"!lib/log/\"]\n",
	);
	assert!(reads(&both, "lib/a") && !reads(&both, "lib/log/a") && !reads(&both, "a"));
	let by_file =
		only_check("[check.x]\ncommand = [\"x\"]\nfile = [\"*.sh\"]\ninput = [\"!log/\"]\n");
	assert!(reads(&by_file, "rule.txt"));
	assert!(!reads(&by_file, "log/a"));
	let whole = only_check("[check.x]\ncommand = [\"x\"]\ninput = [\"!log/\"]\n");
	assert!(reads(&whole, "rule.txt"));
	assert!(!reads(&whole, "log/a"));
	assert!(
		only_check("[check.shell-lint]\ninput = [\"!log/\"]\n")
			.input
			.is_none()
	);
	let web = only_check("[check.web]\ninput = [\"!a\"]\n");
	assert!(reads(&web, "b") && !reads(&web, "a"));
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
	assert!(!text(
		"[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\ninput = []\n"
	));
}

#[test]
fn check_that_runs_tests_leaves_nothing_out() {
	for name in ["coverage", "test"] {
		let setting = format!("[check.{name}]\n");
		for path in ["NOTE.md", "LICENSE", ".gitignore", "check.toml"] {
			assert!(reads(&listed(&setting), path), "{name} {path}");
		}
		let adding = listed(&format!("[check.{name}]\ninput = [\"!/doc/**\"]\n"));
		assert!(reads(&adding, "src/lib.rs"), "{name}");
		assert!(!reads(&adding, "doc/other.md"), "{name}");
	}
}
