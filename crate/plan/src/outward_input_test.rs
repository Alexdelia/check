use std::path::{Path, PathBuf};

use crate::outward_input::{OutwardDifference, OutwardInput};
use crate::test_support::bench::Bench;
use crate::test_support::outcome::ready;

const PLACE: &str = "cache/0/tree";

fn difference(bench: &Bench, setting: &str) -> Option<OutwardDifference> {
	bench.setting(setting);
	let place = bench.folder.path().canonicalize().unwrap().join(PLACE);
	ready(&bench.plan(), "a")
		.outward
		.difference(&bench.disk.root, &place, &|_| false)
		.unwrap()
}

fn lost(path: &str) -> OutwardDifference {
	OutwardDifference::Lost(PathBuf::from(path))
}

fn bench() -> Bench {
	let bench = Bench::new("", &[("a.txt", "a"), ("sub/b.txt", "b")]);
	bench.disk.write("../cache/0/tree/sub/b.txt", "b");
	bench.disk.write("../deny", "1");
	bench
}

#[test]
fn every_way_to_name_a_file_beside_the_repository_is_compared() {
	let bench = bench();
	for (setting, path) in [
		("command = [\"x\", \"../deny\"]", "../deny"),
		("command = [\"x\", \"--rule=../deny\"]", "../deny"),
		("command = [\"x\", \"{root}/../deny\"]", "../deny"),
		("command = [\"x\"]\nenv = { RULE = \"../deny\" }", "../deny"),
		(
			"command = [\"x\", \"../../deny\"]\ndirectory = \"sub\"",
			"sub/../../deny",
		),
		("command = [\"x\", \"..\"]", ".."),
	] {
		let text = format!("[check.a]\n{setting}\ninput = [\"*.txt\"]\n");
		assert_eq!(difference(&bench, &text), Some(lost(path)), "{setting}");
	}
}

#[test]
fn configuration_that_another_one_extends_is_compared() {
	let bench = bench();
	bench.disk.write("a.py", "");
	bench.disk.write("ruff.toml", "extend = \"../deny\"\n");
	let text = "[check.a]\npreset = \"ruff\"\n";
	assert_eq!(difference(&bench, text), Some(lost("../deny")));
}

#[test]
fn file_that_reads_the_same_from_both_places_is_no_difference() {
	let bench = bench();
	let absolute = bench.folder.path().canonicalize().unwrap().join("deny");
	for argument in ["../gone", "a.txt", absolute.to_str().unwrap()] {
		let text = format!("[check.a]\ncommand = [\"x\", \"{argument}\"]\ninput = [\"*.txt\"]\n");
		assert_eq!(difference(&bench, &text), None, "{argument}");
	}
	bench.disk.write("../cache/0/deny", "1");
	let named = "[check.a]\ncommand = [\"x\", \"../deny\"]\ninput = [\"*.txt\"]\n";
	assert_eq!(difference(&bench, named), None);
	bench.disk.write("../cache/0/deny", "2");
	assert_eq!(difference(&bench, named), Some(lost("../deny")));
}

#[test]
fn file_that_only_the_copy_finds_is_seen() {
	let bench = bench();
	bench.disk.write("../cache/0/lock", "");
	let text = "[check.a]\ncommand = [\"x\", \"../lock\"]\ninput = [\"*.txt\"]\n";
	let Some(OutwardDifference::Seen(path)) = difference(&bench, text) else {
		panic!("the copy sees its own lock");
	};
	assert!(path.ends_with("cache/0/tree/../lock"), "{path:?}");
}

#[test]
fn configuration_above_is_compared_in_every_folder_but_the_known_one() {
	let bench = bench();
	let input = OutwardInput {
		above_set: [PathBuf::from(".cargo/config.toml")].into(),
		..OutwardInput::default()
	};
	let place = bench.folder.path().canonicalize().unwrap().join(PLACE);
	let compared = |known: &Path| {
		input
			.difference(&bench.disk.root, &place, &|path| path.starts_with(known))
			.unwrap()
	};
	let nowhere = Path::new("/nowhere");
	assert_eq!(compared(nowhere), None);
	bench.disk.write("../.cargo/config.toml", "1");
	assert_eq!(compared(nowhere), None);
	bench.disk.write("../cache/.cargo/config.toml", "2");
	let home = place.parent().unwrap().parent().unwrap();
	assert_eq!(
		compared(nowhere),
		Some(OutwardDifference::Seen(home.join(".cargo/config.toml")))
	);
	assert_eq!(compared(home), None);
}
