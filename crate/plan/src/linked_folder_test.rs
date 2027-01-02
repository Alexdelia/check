use std::fs;
use std::path::PathBuf;

use crate::test_support::bench::Bench;
use crate::test_support::outcome::ready;

const FILE: &str = "[check.a]\ncommand = [\"x\", \"data/\"]\nfile = [\"*.txt\"]\ninput = []\n";
const PROJECT: &str = "[check.a]\ncommand = [\"x\"]\ninput = [\"data\"]\n";

fn linked(setting: &str) -> Bench {
	let bench = Bench::new(
		setting,
		&[
			("a.txt", ""),
			("../data/one", "1"),
			("../data/deep/two", "1"),
		],
	);
	bench.disk.link("data", "../data");
	bench
}

#[test]
fn folder_beside_the_project_counts_by_its_content() {
	let change_list: [fn(&Bench); 5] = [
		|bench| bench.disk.write("../data/one", "2"),
		|bench| bench.disk.write("../data/deep/two", "2"),
		|bench| bench.disk.write("../data/deep/new", ""),
		|bench| bench.disk.remove("../data/one"),
		|bench| bench.disk.mode("../data/one", 0o755),
	];
	for setting in [FILE, PROJECT] {
		for change in change_list {
			let bench = linked(setting);
			bench.pass();
			assert_eq!(bench.outcome(), ["a passed 1"]);
			change(&bench);
			assert!(bench.outcome()[0].starts_with("a run "), "{setting}");
		}
	}
}

#[test]
fn folder_that_git_ignores_counts_behind_a_link() {
	let mut bench = Bench::new(PROJECT, &[]);
	bench.ignore("made/one", "1");
	bench.disk.link("data", "made");
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.disk.write("made/one", "2");
	assert_eq!(bench.outcome(), ["a run project: input data changed"]);
}

#[test]
fn links_inside_the_folder_are_followed_once() {
	let bench = linked(PROJECT);
	bench.disk.write("../other/three", "1");
	bench.disk.link("../data/loop", ".");
	bench.disk.link("../data/other", "../other");
	bench.disk.link("../data/gone", "nowhere");
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	for name in ["../other/three", "../data/nowhere"] {
		bench.disk.write(name, "2");
		assert_eq!(
			bench.outcome(),
			["a run project: input data changed"],
			"{name}"
		);
		bench.pass();
	}
}

#[test]
fn folder_too_large_to_read_is_named() {
	let bench = linked(PROJECT);
	assert_eq!(ready(&bench.plan(), "a").unkeyed, None);
	for number in 0_i32..5000_i32 {
		fs::write(bench.disk.path(&format!("../data/{number}")), "").unwrap();
	}
	assert_eq!(
		ready(&bench.plan(), "a").unkeyed,
		Some(PathBuf::from("data"))
	);
}
