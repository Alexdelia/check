use std::fs;

use futures::FutureExt as _;
use pipeline::{Budget as _, Grant, MachineBudget};

use crate::cargo_project::cargo_project;
use crate::project::Project;
use crate::started::Started;

const CARGO: &str = "
case $1 in
	metadata) echo '{\"packages\":[]}' ;;
	clippy)
		echo \"$CARGO_BUILD_JOBS\" >>\"$top/job.log\"
		echo go >\"$top/started\"
		read -r code <\"$top/gate\"
		exit \"$code\"
		;;
esac
";
const FULL: [&str; 4] = ["run", "full", "--jobs", "8"];
const ONCE: &str = "[check.clippy]\nvariant = [[]]\n";
const TWICE: &str = "[check.clippy]\nvariant = [[], [\"--tests\"]]\n";
const WAITING: &str = "\n[check.waiting]\ncommand = [\"waiting\"]\ninput = [\"**\"]\n";

fn clippy_project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.tool("cargo", CARGO);
	project.tool("waiting", "echo waiting >>\"$top/job.log\"");
	project.write("Cargo.toml", "[workspace]\n");
	project.write("a.rs", "");
	project.commit("cargo");
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project
}

fn end_process(project: &Project, code: &str) {
	fs::write(project.path("gate"), format!("{code}\n")).unwrap();
}

fn job_list(project: &Project) -> Vec<String> {
	let mut job_list: Vec<String> = fs::read_to_string(project.path("job.log"))
		.unwrap()
		.lines()
		.map(str::to_owned)
		.collect();
	job_list.sort_unstable();
	job_list
}

fn other_run(project: &Project, count: u32) -> Grant {
	let grant = MachineBudget::open(&project.path("cache/slot"), 8)
		.acquire(count)
		.now_or_never()
		.unwrap()
		.unwrap();
	assert_eq!(grant.held(), count);
	grant
}

fn wait_for_process(project: &Project) {
	drop(fs::read(project.path("started")).unwrap());
}

#[test]
fn each_process_of_clippy_takes_the_slots_that_are_free() {
	let project = clippy_project(TWICE);
	let other = other_run(&project, 7);
	let run = Started::new(&project, "run", &FULL);
	wait_for_process(&project);
	drop(other);
	end_process(&project, "0");
	wait_for_process(&project);
	drop(other_run(&project, 2));
	end_process(&project, "0");

	assert_eq!(run.end().code, Some(0_i32));
	assert_eq!(job_list(&project), ["1", "6"]);
	drop(other_run(&project, 8));
}

#[test]
fn slot_written_on_clippy_counts_for_nothing() {
	let project = clippy_project(&format!("{ONCE}slot = 2\n"));
	let run = Started::new(&project, "run", &FULL);
	wait_for_process(&project);
	end_process(&project, "0");

	assert_eq!(run.end().code, Some(0_i32));
	assert_eq!(job_list(&project), ["6"]);
}

#[test]
fn slots_go_back_after_a_failure() {
	let project = clippy_project(&format!("{ONCE}{WAITING}"));
	let run = Started::new(&project, "run", &["run", "full", "--jobs", "2"]);
	wait_for_process(&project);
	end_process(&project, "101");

	assert_eq!(run.end().code, Some(1_i32));
	assert_eq!(job_list(&project), ["2", "waiting"]);
}

#[test]
fn slots_go_back_after_a_timeout() {
	let project = clippy_project(&format!("{ONCE}{WAITING}"));
	let argument_list = ["run", "full", "--jobs", "2", "--timeout", "1000"];
	let run = Started::new(&project, "run", &argument_list);
	wait_for_process(&project);

	assert_eq!(run.end().code, Some(1_i32));
	assert_eq!(job_list(&project), ["2", "waiting"]);
}

#[test]
fn slots_go_back_after_an_interrupt() {
	let project = clippy_project(ONCE);
	let run = Started::new(&project, "run", &FULL);
	wait_for_process(&project);
	run.signal(&project, "-INT");

	assert_eq!(run.end().code, Some(130_i32));
	assert_eq!(job_list(&project), ["6"]);
	drop(other_run(&project, 8));
}

#[test]
fn build_and_run_of_the_tests_use_every_slot_they_hold() {
	let project = cargo_project("preset = [\"test\"]\n");
	project.write(
		"build.rs",
		"fn main() {\n\tlet job = std::env::var(\"NUM_JOBS\").unwrap();\n\tstd::fs::write(\"../job.log\", format!(\"{job}\\n\")).unwrap();\n}\n",
	);
	project.write(
		"tests/sample.rs",
		"#[test]\nfn writes() {\n\tlet count = std::env::var(\"NEXTEST_TEST_THREADS\").unwrap();\n\tstd::fs::write(\"../thread.log\", count).unwrap();\n}\n",
	);
	let run = project.check(&FULL);
	assert_eq!(run.code, Some(0_i32), "{text}", text = run.error_text());
	assert_eq!(job_list(&project), ["6"]);
	assert_eq!(fs::read_to_string(project.path("thread.log")).unwrap(), "6");
}
