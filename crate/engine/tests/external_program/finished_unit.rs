use std::fs;

use crate::project::Project;
use crate::started::{Started, wait_until};

const FILE_COUNT: usize = 6;
const GATED: &str = r#"
echo "$1" >>"$top/judged.log"
if [ "$1" = f5.txt ] && mkdir "$top/first" 2>/dev/null; then
	echo go >"$top/started"
	read -r _ <"$top/gate"
fi
if grep --quiet bad "$1"; then
	echo "$1:1:1: error: it is bad"
	exit 1
fi
"#;
const SETTING: &str =
	"[check.a]\ncommand = [\"gated\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n";

fn gated_project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.tool("gated", GATED);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	for number in 0..FILE_COUNT {
		project.write(
			&format!("f{number}.txt"),
			if number == 1 { "bad\n" } else { "good\n" },
		);
	}
	project
}

fn wait_for_the_last_file(project: &Project) {
	drop(fs::read(project.path("started")).unwrap());
	wait_until(&|| project.line_count("judged.log") == FILE_COUNT);
}

fn is_stored(project: &Project) -> bool {
	project
		.shown(&["run", "plan", "full", "--name", "a"])
		.contains("a 1 file")
}

fn judged_list(project: &Project) -> Vec<String> {
	let mut judged_list: Vec<String> = fs::read_to_string(project.path("judged.log"))
		.unwrap()
		.lines()
		.map(ToOwned::to_owned)
		.collect();
	judged_list.sort();
	judged_list
}

fn only_the_last_file_is_left(project: &Project, case: &str) {
	fs::remove_file(project.path("judged.log")).unwrap();
	fs::create_dir_all(project.path("first")).unwrap();
	assert_eq!(project.code(&["run", "full"]), 1_i32, "{case}");
	assert_eq!(judged_list(project), ["f5.txt"], "{case}");
}

#[test]
fn stopped_run_keeps_the_files_it_finished_and_names_the_failure() {
	for signal in ["-INT", "-TERM", "-HUP"] {
		let project = gated_project(SETTING);
		let run = Started::new(&project, "run", &["run", "full", "--jobs", "1"]);
		wait_for_the_last_file(&project);
		run.signal(&project, signal);
		let captured = run.end();
		let shown = project.masked(&captured);

		assert!(!captured.passed(), "{signal}");
		assert!(shown.contains("KO a"), "{signal} {shown}");
		assert!(shown.contains("f1.txt:1:1"), "{signal} {shown}");
		assert!(shown.contains("it is bad"), "{signal} {shown}");
		assert!(
			shown.contains("stopped: the rest was not judged"),
			"{signal} {shown}"
		);
		only_the_last_file_is_left(&project, signal);
	}
}

#[test]
fn killed_run_keeps_the_files_it_finished() {
	let project = gated_project(SETTING);
	let run = Started::new(&project, "run", &["run", "full", "--jobs", "1"]);
	wait_for_the_last_file(&project);
	wait_until(&|| is_stored(&project));
	run.signal(&project, "-KILL");
	drop(run.end());
	fs::write(project.path("gate"), "go\n").unwrap();

	only_the_last_file_is_left(&project, "KILL");
}

#[test]
fn timed_out_run_keeps_the_files_it_finished_and_names_the_failure() {
	let project = gated_project(SETTING);

	let shown = project.shown(&["run", "full", "--jobs", "1", "--timeout", "1500"]);

	assert!(shown.contains("f1.txt:1:1"), "{shown}");
	assert!(shown.contains("timed out after"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	only_the_last_file_is_left(&project, "time limit");
}

#[test]
fn file_that_moved_before_the_stop_is_not_kept() {
	let project = gated_project(SETTING);
	let run = Started::new(&project, "run", &["run", "full", "--jobs", "1"]);
	wait_for_the_last_file(&project);
	project.write("f2.txt", "bad\n");
	run.signal(&project, "-INT");
	drop(run.end());
	fs::remove_file(project.path("judged.log")).unwrap();

	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(judged_list(&project), ["f2.txt", "f5.txt"]);
}

#[test]
fn check_stopped_by_fail_fast_keeps_the_files_it_finished_and_names_the_failure() {
	let project = gated_project(&format!(
		"{SETTING}\n[check.b]\ncommand = [\"late\"]\ninput = [\"**\"]\n"
	));
	project.tool("late", "read -r _ <\"$top/late\"; exit 1");
	drop(project.fifo("late"));
	let run = Started::new(
		&project,
		"run",
		&["run", "full", "fail-fast", "--jobs", "4"],
	);
	wait_for_the_last_file(&project);
	wait_until(&|| is_stored(&project));
	fs::write(project.path("late"), "go\n").unwrap();
	let captured = run.end();
	let shown = project.masked(&captured);

	assert_eq!(captured.code, Some(1_i32), "{shown}");
	assert!(shown.contains("f1.txt:1:1"), "{shown}");
	assert!(
		shown.contains("fail-fast: the rest was not judged"),
		"{shown}"
	);
	fs::remove_file(project.path("judged.log")).unwrap();
	assert_eq!(project.code(&["run", "full", "--name", "a"]), 1_i32);
	assert_eq!(judged_list(&project), ["f5.txt"]);
}

#[test]
fn stopped_run_keeps_no_file_when_it_changed_a_tracked_one() {
	let project = gated_project(SETTING);
	project.write("index.md", "old\n");
	project.commit("index");
	project.tool(
		"gated",
		&format!("if [ \"$1\" = f0.txt ]; then echo new >index.md; fi\n{GATED}"),
	);
	let run = Started::new(&project, "run", &["run", "full", "--jobs", "1"]);
	wait_for_the_last_file(&project);
	run.signal(&project, "-INT");
	drop(run.end());
	fs::remove_file(project.path("judged.log")).unwrap();
	project.write("index.md", "new\n");

	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(judged_list(&project).len(), FILE_COUNT);
}
