use std::fs;
use std::path::PathBuf;

use tree::{ObjectFormat, ObjectId};
use workspace::Target;

use crate::test_support::bench::Bench;

const FILE_LIST: [(&str, &str); 2] = [("a/b.txt", "b"), ("c.txt", "c")];
const OWN: &str = "[check.typos]\ncommand = [\"x\"]\nfile = [\"*.txt\"]\ninput = []\n";
const TYPOS: &str = "[check.typos]\nfile = [\"*.txt\"]\n";

fn bench(setting: &str) -> Bench {
	let mut bench = Bench::new(setting, &FILE_LIST);
	bench.as_base();
	bench
}

fn is_whole(bench: &Bench) -> bool {
	let outcome = bench.outcome();
	["a/b.txt", "c.txt"]
		.iter()
		.all(|name| outcome[0].contains(name))
}

fn is_untouched(bench: &Bench) -> bool {
	bench.outcome()[0].ends_with(" skipped Untouched")
}

#[test]
fn configuration_that_is_gone_widens_until_all_passed() {
	let named = OWN.replace("\"x\"", "\"x\", \"../rule\"");
	let input = OWN.replace("[]", "[\"local/word\"]");
	for (setting, place) in [
		(TYPOS, "typos.toml"),
		(TYPOS, "a/typos.toml"),
		(TYPOS, "../typos.toml"),
		(&named, "../rule"),
		(&input, "local/word"),
	] {
		let mut bench = bench(setting);
		bench.ignore(place, "1");
		assert!(is_whole(&bench), "{place}");
		bench.fail("typos");

		bench.disk.remove(place);
		for _ in 0..2_u8 {
			assert!(
				is_whole(&bench),
				"{place}: {found:?}",
				found = bench.outcome()
			);
			bench.fail("typos");
		}
		bench.option.path_list = vec![PathBuf::from("c.txt")];
		bench.pass();
		bench.option.path_list.clear();
		assert!(bench.outcome()[0].contains("a/b.txt"), "{place}");

		bench.pass();
		assert!(
			is_untouched(&bench),
			"{place}: {found:?}",
			found = bench.outcome()
		);
	}
}

#[test]
fn link_whose_outside_file_is_gone_widens_until_all_passed() {
	let mut bench = bench("[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\"]\n");
	bench.disk.write("../outside.md", "1");
	bench.disk.link("link.txt", "../outside.md");
	bench.as_base();
	bench.pass();

	bench.disk.remove("../outside.md");

	assert!(bench.outcome()[0].starts_with("a run project"));
	bench.pass();
	assert!(is_untouched(&bench));
}

#[test]
fn commit_does_not_miss_a_file_it_never_saw() {
	let mut bench = bench(TYPOS);
	bench.ignore("a/typos.toml", "1");
	bench.pass();

	bench.target = Target::Index(None);
	assert!(is_untouched(&bench), "{found:?}", found = bench.outcome());

	bench.target = Target::Worktree;
	bench.disk.remove("a/typos.toml");
	assert!(is_whole(&bench));
}

#[test]
fn commit_knows_what_a_run_by_hand_read_above_the_repository() {
	let mut bench = bench(TYPOS);
	bench.ignore("../typos.toml", "1");
	bench.pass();
	bench.disk.remove("../typos.toml");

	bench.target = Target::Index(None);

	assert!(is_whole(&bench));
}

#[test]
fn link_out_and_back_is_no_outside_configuration() {
	for target in ["absolute", "../work/dx/real.toml", "../back.toml"] {
		let mut bench = Bench::new(TYPOS, &FILE_LIST);
		bench.disk.write("dx/real.toml", "1");
		let real = bench.disk.path("dx/real.toml");
		let shown = real.to_str().unwrap().to_owned();
		bench.disk.link("../back.toml", &shown);
		bench.disk.link(
			"typos.toml",
			if target == "absolute" { &shown } else { target },
		);
		bench.as_base();
		assert!(
			is_untouched(&bench),
			"{target}: {found:?}",
			found = bench.outcome()
		);

		bench.disk.write("dx/real.toml", "2");
		assert!(is_whole(&bench), "{target}");
		bench.pass();
		bench.target = Target::Index(None);
		assert!(bench.outcome()[0].contains("passed 2"), "{target}");
		fs::remove_file(&real).unwrap();
		assert!(
			is_whole(&bench),
			"{target}: {found:?}",
			found = bench.outcome()
		);
	}
}

#[test]
fn pass_speaks_only_for_the_files_it_judged() {
	for kept in [None, Some("repaired")] {
		let mut bench = bench(TYPOS);
		bench.ignore("../typos.toml", "1");
		bench.pass();
		bench.disk.remove("../typos.toml");

		match kept {
			None => bench.disk.remove("c.txt"),
			Some(text) => bench.disk.write("c.txt", text),
		}
		bench.pass();
		bench.disk.write("c.txt", "c");

		for _ in 0..2_u8 {
			let found = bench.outcome();
			assert!(found[0].contains("c.txt"), "{kept:?}: {found:?}");
			bench.fail("typos");
		}
		bench.pass();
		assert!(is_untouched(&bench), "{kept:?}");
	}
}

#[test]
fn pass_does_not_speak_for_a_base_it_never_saw() {
	let mut bench = bench(TYPOS);
	bench.ignore("../typos.toml", "1");
	bench.pass();
	bench.disk.remove("../typos.toml");
	bench.pass();

	bench.disk.write("later.txt", "l");
	bench.as_base();
	bench.base.as_mut().unwrap().commit = ObjectId::of_blob(ObjectFormat::Sha1, b"later");

	let found = bench.outcome();
	assert!(found[0].contains("later.txt"), "{found:?}");
	bench.pass();
	assert!(is_untouched(&bench));
}
