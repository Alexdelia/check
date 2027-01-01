use std::fs;

use crate::gate::{FULL, LOG, gated_project};
use crate::project::Project;
use crate::started::Started;
use crate::when_watched::when_watched;

const SETTING: &str =
	"[check.a]\ncommand = [\"gated\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n";
const TRACES: &str = "strace --seccomp-bpf --follow-forks -e trace=openat -o /dev/null true";

fn stopped_while_watched(rest: &str) -> Project {
	let project = gated_project(
		SETTING,
		&format!(
			"if {watched} && [ \"$1\" = b.txt ]; then echo go >\"$top/started\"; read -r _ <\"$top/gate\"; fi\n{rest}",
			watched = when_watched()
		),
	);
	project.write("b.txt", "b\n");
	project.commit("second");
	fs::write(project.path("gate.count"), "1").unwrap();
	let run = Started::new(&project, "run", &["run", "full", "--jobs", "1"]);
	drop(fs::read(project.path("started")).unwrap());
	for (name, text) in [("a.txt", "a\n"), ("b.txt", "b\n")] {
		project.write(name, "other\n");
		project.write(name, text);
	}
	fs::write(project.path("gate"), "go\n").unwrap();
	drop(fs::read(project.path("started")).unwrap());
	run.signal(&project, "-INT");
	assert!(!run.end().passed());
	assert_eq!(project.line_count(LOG), 4);
	project
}

#[test]
fn file_that_failed_only_because_it_was_watched_is_no_stored_failure() {
	let project = stopped_while_watched(&format!(
		"if {watched}; then echo \"$1:1:1: error: it is watched\"; exit 1; fi",
		watched = when_watched()
	));

	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count(LOG), 6);
}

#[test]
fn file_that_passed_only_because_it_was_watched_is_no_stored_pass() {
	let project = stopped_while_watched(&format!("{TRACES}\n{watched}", watched = when_watched()));

	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.line_count(LOG), 6);
}
