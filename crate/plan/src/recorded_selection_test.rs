use std::os::unix::fs::symlink;

use trace::Access;

use crate::RecordEnd;
use crate::recorded_test::{LATER, keep, trace_of};
use crate::test_support::bench::Bench;
use crate::test_support::outcome::ready;

const ACCESS_LIST: [(&str, Access); 3] = [
	("README.md", Access::Stat),
	("rule.toml", Access::Read),
	("tool/walk.sh", Access::Read),
];

fn kept(command: &str, input: &str) -> Bench {
	let mut bench = Bench::new(
		&format!("[check.a]\ncommand = [{command}]\n{input}\n"),
		&[
			("README.md", "a"),
			("rule.toml", "a"),
			("tool/walk.sh", "a"),
		],
	);
	bench.records = false;
	bench.pass();
	symlink("tool/walk.sh", bench.disk.path("go")).unwrap();
	let trace = trace_of(&bench, &ACCESS_LIST);
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	bench
}

fn runs_after(command: &str, input: &str, name: &str) -> bool {
	let bench = kept(command, input);
	assert_eq!(bench.outcome(), ["a passed 1"], "{command} {input}");
	bench.disk.write(name, "b");
	bench.outcome().concat().starts_with("a run project")
}

#[test]
fn command_whose_input_takes_every_file_away_runs_all_the_same() {
	for input in ["input = [\"!**\"]", "input = [\"!**\", \"gone\"]"] {
		let bench = Bench::new(
			&format!("[check.a]\ncommand = [\"x\"]\n{input}\n"),
			&[("a.txt", "a")],
		);
		assert_eq!(bench.outcome(), ["a run project: new"], "{input}");
	}
}

#[test]
fn file_the_command_names_counts_unless_it_is_taken_by_its_name() {
	for (command, pattern_list, expected) in [
		("\"tool/walk.sh\"", "\"!**\"", true),
		("\"bash\", \"tool/walk.sh\"", "\"!**\", \"rule.toml\"", true),
		("\"bash\", \"-c\", \"tool/walk.sh; x\"", "\"!**\"", true),
		("\"./go\"", "\"!**\"", true),
		("\"x\"", "\"!**\"", false),
		("\"tool/walk.sh\"", "\"!walk.sh\"", false),
		("\"bash\", \"tool/walk.sh\"", "\"!tool/\"", false),
	] {
		let input = format!("input = [{pattern_list}]");
		assert_eq!(
			runs_after(command, &input, "tool/walk.sh"),
			expected,
			"{command} {input}"
		);
	}
	let only = "input = [\"!**\", \"rule.toml\"]";
	assert!(!runs_after("\"tool/walk.sh\"", only, "README.md"));
	assert!(runs_after("\"tool/walk.sh\"", only, "rule.toml"));
}

#[test]
fn way_out_names_what_was_read_but_not_what_the_command_names() {
	let bench = kept("\"tool/walk.sh\"", "");
	bench.disk.write("README.md", "b");
	let plan = bench.plan();
	let reason = ready(&plan, "a").reason.as_ref().unwrap();
	assert_eq!(reason.to_string(), "README.md changed, only looked at");
	assert_eq!(
		reason.way_out(),
		Some("input = [\"!**\", \"rule.toml\"] counts only what it read")
	);
	bench.disk.write("rule.toml", "b");
	let other = bench.plan();
	assert_eq!(ready(&other, "a").reason.as_ref().unwrap().way_out(), None);
}
