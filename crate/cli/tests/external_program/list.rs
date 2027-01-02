use assert_cmd::Command;
use insta::assert_snapshot;

use crate::project::{Project, ended};

const READER_LEFT: &str = "exec 3> >(true); wait $!; check list >&3";

#[test]
fn the_checks_of_the_setting_file() {
	assert_snapshot!(Project::sample().check(&["list"]).output, @"
	merge-conflict  commit  file     merge-conflict
	final-newline   commit  file     final-newline
	word            push    project  bash -c '! grep --line-number forbidden data.txt'
	");
}

#[test]
fn the_presets_need_no_setting_file() {
	let project = Project::bare(&[]);
	let list = project.check(&["list", "--preset"]);
	assert_eq!(list.code, Some(0_i32), "{list:?}");
	let row = |name: &str| {
		list.output
			.lines()
			.find(|line| line.split(' ').next() == Some(name))
			.unwrap_or_else(|| panic!("no {name}: {list:?}"))
	};
	assert!(row("file-size").ends_with("  limit"), "{list:?}");
	assert!(row("commit-message").contains("pattern"), "{list:?}");
	assert!(row("shellcheck").ends_with("shell script lint"), "{list:?}");
	let word_list = |name: &str| row(name).split_whitespace().collect::<Vec<_>>().join(" ");
	assert!(
		word_list("shfmt").starts_with("shfmt shfmt commit *.bash"),
		"{list:?}"
	);
	assert!(word_list("shfmt").contains(" fix "), "{list:?}");
	assert!(
		word_list("clippy").starts_with("clippy cargo push project - "),
		"{list:?}"
	);
	assert!(
		word_list("typos").starts_with("typos typos commit ** fix "),
		"{list:?}"
	);
	assert!(
		word_list("line-ending").starts_with("line-ending - commit ** fix "),
		"{list:?}"
	);
}

#[test]
fn a_reader_that_left_is_not_an_error_message() {
	let project = Project::sample();
	let ended = ended(
		project
			.sandboxed(Command::new("bash"), &project.root())
			.args(["-c", READER_LEFT]),
	);
	assert_eq!(ended.error, "", "{ended:?}");
	assert_ne!(ended.code, Some(101_i32), "{ended:?}");
}

#[test]
fn every_kind_of_check_is_listed() {
	let project = Project::new(&[(
		"check.toml",
		"preset = [\"commit-message\"]\n\n[check.form]\nformat = [\"cat\"]\nfile = [\"*.txt\"]\ninput = []\nstage = \"manual\"\n\n[check.part]\ncommand = [\"true\"]\nmarker = \"part.toml\"\n",
	)]);
	assert_snapshot!(project.check(&["list"]).output, @"
	commit-message  message  file                 commit-message
	form            manual   file                 cat
	part            push     directory:part.toml  true
	");
	let document = project.check(&["list", "--json"]).document();
	assert_eq!(document["check"][1]["command"][0], "cat");
	assert_eq!(document["check"][2]["unit"], "directory:part.toml");
	let preset = project.check(&["list", "--preset", "--json"]).document();
	assert_eq!(preset["preset"][0]["name"], "actionlint");
	assert_eq!(preset["preset"][0]["fix"], false);
	assert_eq!(preset["preset"][0]["unit"], "project");
}
