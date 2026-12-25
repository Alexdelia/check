use crate::PresetReach;
use crate::preset::test_support::Request;

const WORKFLOW: &str = ".github/workflows/a.yml";

fn reach(run: &str) -> PresetReach {
	Request::default()
		.file(
			WORKFLOW,
			&format!("jobs:\n  a:\n    steps:\n      - {run}\n"),
		)
		.listed()
		.reach("actionlint")
}

#[test]
fn script_sourced_by_a_step_makes_every_file_an_input() {
	for run in [
		"run: source ./script/lib.inc",
		"run: . lib",
		"run: |\n          a=1; . \"$b/lib.sh\"",
		"run: |\n          source lib.sh",
	] {
		assert_eq!(reach(run), PresetReach::every_file(), "{run}");
	}
	assert_eq!(
		Request::default().reach("actionlint"),
		PresetReach::every_file()
	);
}

#[test]
fn step_that_sources_nothing_adds_no_input() {
	for run in [
		"run: ./source.sh",
		"uses: ./act",
		"run: ls .",
		"run: cp a ./b",
	] {
		assert_eq!(reach(run), PresetReach::default(), "{run}");
	}
}

#[test]
fn lint_knows_when_a_file_appears() {
	assert_eq!(Request::default().command("actionlint").listing, ["**"]);
}
