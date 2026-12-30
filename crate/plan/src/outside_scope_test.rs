use std::path::PathBuf;

use crate::test_support::bench::Bench;

const FILE_LIST: [(&str, &str); 2] = [("a/b.txt", "b"), ("c.md", "c")];
const OTHER: &str = "[check.other]\ncommand = [\"y\", \"{file}\"]\nfile = [\"*.md\"]\ninput = []\n";
const TYPOS: &str = "[check.typos]\nfile = [\"*.txt\"]\n";

fn based(setting: &str, prepare: impl Fn(&mut Bench)) -> Bench {
	let mut bench = Bench::new(&format!("{setting}{OTHER}"), &FILE_LIST);
	prepare(&mut bench);
	bench.as_base();
	bench
}

fn command(argument_list: &str, input: &str) -> String {
	format!("[check.a]\ncommand = [{argument_list}]\nfile = [\"*.txt\"]\ninput = [{input}]\n")
}

#[test]
fn configuration_the_tree_does_not_hold_widens_the_check_that_reads_it() {
	let found = TYPOS.to_owned();
	let given = format!("{TYPOS}config = \"local/t.toml\"\n");
	let case_list: [(&str, &str); 6] = [
		(&found, "a/typos.toml"),
		(&found, "../typos.toml"),
		(&given, "local/t.toml"),
		(&command("\"x\", \"--rule=local/rule\"", ""), "local/rule"),
		(&command("\"x\", \"../rule\"", ""), "../rule"),
		(&command("\"x\"", "\"local/word\""), "local/word"),
	];
	for (setting, place) in case_list {
		let bench = based(setting, |bench| bench.ignore(place, "1"));

		let outcome = bench.outcome();

		assert!(outcome[0].contains(" run a/b.txt"), "{place}: {outcome:?}");
		assert_eq!(outcome[1], "other skipped Untouched", "{place}");
	}
}

#[test]
fn configuration_the_tree_holds_or_that_is_not_there_widens_nothing() {
	for setting in [TYPOS, &command("\"x\", \"../rule\"", "\"local/word\"")] {
		let bench = based(setting, |bench| bench.disk.write("typos.toml", "1"));

		assert!(
			bench.outcome()[0].ends_with(" skipped Untouched"),
			"{setting}"
		);
	}
}

#[test]
fn program_the_tree_does_not_hold_widens_nothing() {
	for program in ["local/x", "../x"] {
		let bench = based(&command(&format!("\"{program}\""), ""), |bench| {
			bench.ignore(program, "1");
		});

		assert_eq!(bench.outcome()[0], "a skipped Untouched", "{program}");
	}
}

#[test]
fn project_that_reads_an_outside_file_is_judged() {
	let setting = "[check.a]\ncommand = [\"x\"]\ninput = [\"local/word\", \"*.txt\"]\n";
	let bench = based(setting, |prepared| prepared.ignore("local/word", "1"));
	assert_eq!(bench.outcome()[0], "a run project: new");
	bench.pass();
	assert_eq!(bench.outcome()[0], "a passed 1");

	let crate_setting = "[check.clippy]\n";
	let manifest = "[package]\nname = \"a\"\n[dependencies]\nlibrary = { path = \"../library\" }\n";
	let dependent = based(crate_setting, |prepared| {
		prepared.disk.write("Cargo.toml", manifest);
		prepared.disk.write("src/lib.rs", "");
		prepared
			.disk
			.write("../library/Cargo.toml", "[package]\nname = \"library\"\n");
	});
	assert!(dependent.outcome()[0].starts_with("clippy run project"));
}

#[test]
fn project_that_reads_a_link_out_of_the_tree_is_judged() {
	let setting = "[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\"]\n";
	for (target, first) in [
		("../outside.md", "a run project: new"),
		("c.md", "a skipped Untouched"),
		("gone.md", "a skipped Untouched"),
	] {
		let bench = based(setting, |bench| {
			bench.disk.write("../outside.md", "1");
			bench.disk.link("link.txt", target);
		});

		assert_eq!(bench.outcome()[0], first, "{target}");
	}
}

#[test]
fn asked_file_is_judged_alone_whatever_the_configuration() {
	let mut bench = Bench::new(TYPOS, &[("a.txt", "a"), ("b.txt", "b")]);
	bench.ignore("../typos.toml", "1");
	bench.as_base();
	bench.option.path_list = vec![PathBuf::from("a.txt")];

	assert_eq!(bench.outcome(), ["typos run a.txt: new"]);
}
