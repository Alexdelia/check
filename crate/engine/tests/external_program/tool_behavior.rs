use std::fs;

use insta::assert_snapshot;

use crate::project::Project;

const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\ninput = [\"**\"]\n";

fn project(body: &str) -> Project {
	let project = Project::new(SETTING);
	project.tool("tool", body);
	project
}

#[test]
fn hanging_tool_that_ignores_the_first_signal_is_stopped_at_its_timeout() {
	let project = project(
		"trap '' TERM INT\necho started\nwhile ((SECONDS < 30)); do read -r -t 1 <>\"$top/never\"; done",
	);
	drop(project.fifo("never"));

	let shown = project.shown(&["run", "full", "--timeout", "300"]);
	let line = shown.lines().nth(1).unwrap();
	let (known, load) = line.split_once(", load ").unwrap();
	assert!(load.ends_with(" processors"), "{shown}");

	assert_snapshot!("timed_out", shown.replace(line, known));
	assert_eq!(
		project.shown(&["run", "plan", "full"]),
		"a new\nexit Some(0)\n"
	);
}

#[test]
fn flood_is_cut_and_never_passes() {
	let project = project("line=$(printf '%04000d' 0)\nyes \"$line\"");

	let output = project.shown(&["run", "full"]);
	let shown = output
		.split_inclusive('\n')
		.skip_while(|line| line.starts_with("RUN a "))
		.collect::<String>();
	let head: String = shown.chars().take(600).collect();

	assert!(
		shown.starts_with("KO a TIME\nerror: stopped after 64 MiB of output\n"),
		"{head}"
	);
	assert!(shown.ends_with("KO 0|1/1 TIME a\nexit Some(1)\n"));
	assert!(shown.lines().count() < 30);
	assert!(shown.lines().all(|line| line.len() < 320));
}

#[test]
fn daemon_left_behind_does_not_hold_the_run() {
	let project = project("sleep 600 &\necho $! >\"$top/daemon\"\necho done");

	let shown = project.shown(&["run", "full"]);
	let daemon = fs::read_to_string(project.path("daemon")).unwrap();
	assert_eq!(
		shown,
		format!(
			"warning: a: left running: sleep (pid {pid}), ended\nOK 1|0/1 TIME\nexit Some(0)\n",
			pid = daemon.trim()
		)
	);
	let state = fs::read_to_string(format!("/proc/{pid}/comm", pid = daemon.trim()));
	assert_ne!(state.unwrap_or_default().trim(), "sleep");
}

#[test]
fn tool_that_closes_its_output_is_still_waited_for() {
	let project = project("exec >&- 2>&-\necho late >\"$top/late\"\nexit 1");

	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.line_count("late"), 1);
}
