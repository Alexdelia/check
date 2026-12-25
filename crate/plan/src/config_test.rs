use std::path::PathBuf;

use crate::Block;
use crate::PlanState;
use crate::test_support::bench::Bench;
use crate::test_support::outcome::{planned, ready};

const TYPOS: &str = "preset = [\"typos\"]\n";

fn settled(setting: &str, file_list: &[(&str, &str)]) -> Bench {
	let bench = Bench::new(setting, file_list);
	bench.pass();
	bench
}

fn first_reason(bench: &Bench) -> String {
	bench.outcome()[0]
		.split_once(": ")
		.map_or_else(|| "none".to_owned(), |(_, reason)| reason.to_owned())
}

#[test]
fn configuration_found_by_name_is_seen_when_it_comes_changes_and_goes() {
	let bench = settled(TYPOS, &[("a/b/c.txt", "c"), ("d/e.txt", "e")]);
	assert_eq!(bench.outcome(), ["typos passed 3"]);

	bench.disk.write("a/typos.toml", "1");
	assert_eq!(first_reason(&bench), "config a/typos.toml changed");
	bench.pass();
	bench.disk.write("a/typos.toml", "2");
	assert_eq!(first_reason(&bench), "config a/typos.toml changed");
	bench.disk.remove("a/typos.toml");
	assert_eq!(bench.outcome(), ["typos passed 3"]);
}

#[test]
fn ignored_configuration_counts() {
	let mut bench = settled(TYPOS, &[("a/b/c.txt", "c")]);
	bench.ignore("a/typos.toml", "1");
	assert_eq!(first_reason(&bench), "config a/typos.toml changed");
}

#[test]
fn configuration_in_a_folder_without_a_judged_file_does_not_count() {
	let bench = settled(
		"[check.typos]\nfile = [\"a/**\"]\n",
		&[("a/c.txt", "c"), ("d/e.txt", "e")],
	);
	bench.disk.write("d/typos.toml", "1");
	assert_eq!(bench.outcome(), ["typos passed 1"]);
}

#[test]
fn configuration_above_the_project_counts_whatever_the_depth() {
	let bench = settled(TYPOS, &[("a.txt", "a")]);
	bench.disk.write("../typos.toml", "1");
	assert_eq!(first_reason(&bench), "config ../typos.toml changed");
	bench.pass();

	let deeper = bench.beside("one/two");
	deeper.setting(TYPOS);
	deeper.disk.write("a.txt", "a");
	assert_eq!(deeper.outcome(), ["typos passed 2"]);

	deeper.disk.write("../typos.toml", "2");
	assert_eq!(first_reason(&deeper), "config ../typos.toml changed");
}

#[test]
fn configuration_behind_a_link_is_followed() {
	let bench = settled(TYPOS, &[("a.txt", "a"), ("dx/real.toml", "1")]);
	bench.disk.link("typos.toml", "dx/real.toml");
	bench.pass();
	assert!(!bench.outcome()[0].contains(" run "));
	bench.disk.write("dx/real.toml", "2");
	assert_eq!(first_reason(&bench), "config typos.toml changed");
}

#[test]
fn given_configuration_counts_and_must_exist() {
	let setting = "[check.typos]\nconfig = \"dx/t.toml\"\n";
	let mut bench = settled(setting, &[("a.txt", "a"), ("dx/t.toml", "1")]);
	bench.disk.write("dx/t.toml", "2");
	assert_eq!(first_reason(&bench), "config dx/t.toml changed");

	bench.ignore("dx/t.toml", "3");
	assert_eq!(
		ready(&bench.plan(), "typos").ignored_list,
		[PathBuf::from("dx/t.toml")]
	);

	let mut workspace = bench.workspace();
	bench.disk.remove("dx/t.toml");
	workspace.listing = bench.listing();
	let plan = bench.plan_of(&workspace).unwrap();
	assert!(
		matches!(
			&planned(&plan, "typos").state,
			PlanState::Blocked(Block::MissingFile(path)) if path == "dx/t.toml"
		),
		"{plan:?}"
	);
}

#[test]
fn configuration_outside_of_the_project_counts_by_content() {
	let bench = Bench::new("", &[("a.txt", "a")]);
	let outside = bench
		.disk
		.path("../t.toml")
		.to_string_lossy()
		.replace("work/../", "");
	bench.disk.write("../t.toml", "1");
	bench.setting(&format!("[check.typos]\nconfig = \"{outside}\"\n"));
	bench.pass();
	assert_eq!(bench.outcome(), ["typos passed 2"]);
	bench.disk.write("../t.toml", "2");
	assert_eq!(first_reason(&bench), format!("config {outside} changed"));
}

#[test]
fn directory_without_a_listed_file_is_searched_too() {
	let mut bench = Bench::new(
		"[check.a]\ncommand = [\"cargo\"]\ndirectory = \"made\"\ninput = [\"*.txt\"]\n",
		&[("a.txt", "")],
	);
	bench.ignore("made/other", "");
	bench.pass();
	bench.ignore("made/rust-toolchain.toml", "1");
	assert_eq!(
		first_reason(&bench),
		"config made/rust-toolchain.toml changed"
	);
}

#[test]
fn own_command_that_runs_cargo_sees_its_configuration_above() {
	let bench = settled(
		"[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\"]\n",
		&[("a.txt", "")],
	);
	bench.disk.write("../.cargo/config.toml", "1");
	assert_eq!(first_reason(&bench), "config ../.cargo/config.toml changed");

	let cargo = settled(
		"[check.a]\ncommand = [\"cargo\", \"x\"]\ninput = [\"*.txt\"]\n",
		&[("a.txt", "")],
	);
	cargo.disk.write("rust-toolchain.toml", "1");
	assert_eq!(first_reason(&cargo), "config rust-toolchain.toml changed");
}
