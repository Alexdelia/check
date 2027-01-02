use crate::gate::FULL;
use crate::project::Project;

const GREEN: &str = "OK 1|0/1 TIME\nexit Some(0)\n";
const STORED: &str = "OK 0|0/0 CACHE 1 TIME\nexit Some(0)\n";
const WRITE: &str = "echo \"$EPOCHREALTIME\" >report.xml";

fn project(body: &str) -> Project {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\n");
	project.tool(
		"tool",
		&format!("echo run >>\"$top/tool.log\"\nread -r _ <a.json\n{body}"),
	);
	project.write("a.json", "1\n");
	project.commit("files");
	project
}

fn assert_stored_after_each_edit(project: &Project, label: &str) {
	for turn in 1..=3 {
		project.write("a.json", &format!("{turn}{turn}\n"));
		assert_eq!(project.shown(&FULL), GREEN, "{label} {turn}");
		assert_eq!(project.shown(&FULL), STORED, "{label} {turn}");
		let planned = project.shown(&["run", "plan", "full"]);
		assert_eq!(project.line_count("tool.log"), turn, "{label} {planned}");
	}
}

#[test]
fn report_of_the_last_run_is_no_input_of_the_next_one() {
	for look in ["[ -e report.xml ]", "[ -e report.xml ] && rm report.xml"] {
		for ignored in ["", "report.xml\n"] {
			let project = project(&format!("{look}\n{WRITE}"));
			project.write(".gitignore", ignored);
			assert_stored_after_each_edit(&project, &format!("{look} {ignored}"));
		}
	}
}

#[test]
fn untracked_report_of_a_command_that_asks_git_has_a_verdict() {
	let project = project(&format!(
		"[ -e .git/pyvenv.cfg ]\ngit status --porcelain >/dev/null\n{WRITE}"
	));
	for turn in 1..=2 {
		project.write("a.json", &format!("{turn}{turn}\n"));
		let captured = project.check(&FULL);
		assert_eq!(
			captured.code,
			Some(0_i32),
			"{text}",
			text = captured.error_text()
		);
	}
}

#[test]
fn report_that_is_read_or_committed_stays_an_input() {
	let reading = project(&format!("read -r _ <report.xml\n{WRITE}"));
	reading.write("report.xml", "1\n");
	let shown = reading.shown(&FULL);
	assert!(
		shown.contains("it changes report.xml, which it reads, in each run"),
		"{shown}"
	);
	let committed = project(&format!("[ -e report.xml ]\n{WRITE}"));
	committed.write("report.xml", "1\n");
	committed.commit("report");
	assert_ne!(committed.shown(&FULL), GREEN);
}
