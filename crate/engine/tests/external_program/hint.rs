use insta::assert_snapshot;

use crate::project::Project;

const PARSED: &str = "[check.a]\ncommand = [\"tool\"]\ninput = [\"**\"]\nparser = \"gcc\"\nhint = \"read the guide\"\n";
const RAW: &str = "[check.a]\ncommand = [\"tool\"]\ninput = [\"**\"]\nhint = \"read the guide\"\n";

fn project(setting: &str, body: &str) -> Project {
	let project = Project::new(setting);
	project.tool("tool", body);
	project
}

#[test]
fn hint_is_the_help_of_the_last_error() {
	let project = project(
		PARSED,
		"echo \"a.txt:1:1: error: one\"; echo \"a.txt:2:1: error: two\"; exit 1",
	);

	assert_snapshot!("last_error", project.shown(&["run", "full"]));
}

#[test]
fn hint_follows_the_output_that_nothing_could_read() {
	let long = project(RAW, "echo one; echo two; exit 1");
	assert_snapshot!("raw_output", long.shown(&["run", "full"]));

	let short = project(RAW, "exit 1");
	assert_snapshot!("no_output", short.shown(&["run", "full"]));
}

#[test]
fn pattern_that_matches_nothing_is_told() {
	let setting = "[check.a]\ncommand = [\"tool\"]\ninput = [\"**\"]\nparser = { pattern = \"^(?P<message>odd .*)$\" }\n";
	let told = "warning: the pattern of 'parser' matches no line\n";
	let unmatched = project(setting, "echo even; exit 1").shown(&["run", "full"]);
	assert!(unmatched.contains(told), "{unmatched}");
	let matched = project(setting, "echo odd one; exit 1").shown(&["run", "full"]);
	assert!(!matched.contains(told), "{matched}");
}

#[test]
fn headline_of_the_tool_is_told_once() {
	let shown = project(
		RAW,
		"echo start; echo 'error: bad argument'; echo 'see --help'; exit 1",
	)
	.shown(&["run", "full"]);
	assert!(shown.contains("error: bad argument\n"), "{shown}");
	assert_eq!(shown.matches("bad argument").count(), 1, "{shown}");
}

#[test]
fn check_without_a_finding_shows_no_hint() {
	let passed = project(PARSED, "true");
	assert!(!passed.shown(&["run", "full"]).contains("guide"));

	let killed = project(PARSED, "kill -KILL $$");
	let shown = killed.shown(&["run", "full"]);
	assert!(shown.starts_with("KO "), "{shown}");
	assert!(!shown.contains("guide"), "{shown}");
}

#[test]
fn hint_stays_visible_when_findings_are_left_out() {
	let project = project(
		PARSED,
		"for line in {1..40}; do echo \"a.txt:$line:1: error: odd\"; done; exit 1",
	);

	let shown = project.shown(&["run", "full"]);
	assert_eq!(shown.matches("read the guide").count(), 1, "{shown}");
}
