use crate::gate::{FORCE, FULL, gated_project, saved_note, when_changed};
use crate::project::Project;
use crate::when_watched::when_watched;

const RECORDED: &str = "[check.a]\ncommand = [\"tool\"]\ninput = \"recorded\"\n";
const TRACES: &str = "strace --seccomp-bpf --follow-forks -e trace=openat -o /dev/null true";

fn project(body: &str) -> Project {
	let project = Project::new(RECORDED);
	project.tool("tool", &format!("echo run >>\"$top/tool.log\"\n{body}"));
	project.write("notes.md", "n\n");
	project.commit("files");
	project
}

#[test]
fn check_that_fails_only_when_traced_is_judged_without_a_trace_and_remembered() {
	let watched = when_watched();
	let project = project(&format!("{TRACES}\nif {watched}; then exit 1; fi"));
	let shown = project.shown(&FULL);

	assert_eq!(
		shown,
		"warning: a: it traces another program: result not stored\nOK 1|0/1 TIME\nexit Some(0)\n"
	);
	assert_eq!(project.line_count("tool.log"), 2);
	assert_eq!(
		project.shown(&FULL),
		shown.replace(
			": result not stored\n",
			", as seen in an earlier run: result not stored\nhelp: check --force a traces it again\n"
		)
	);
	assert_eq!(project.line_count("tool.log"), 3);
	assert_eq!(project.shown(&FORCE), shown);
	assert_eq!(project.line_count("tool.log"), 5);
}

#[test]
fn pass_that_the_tracer_can_have_changed_is_asked_again_without_it() {
	let watched = when_watched();
	let project = project(&format!("{TRACES}\nif ! {watched}; then exit 1; fi"));

	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.line_count("tool.log"), 2);
	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.line_count("tool.log"), 3);
}

#[test]
fn failure_that_the_tracer_did_not_change_counts_at_once() {
	let project = project("exit 1");

	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.line_count("tool.log"), 1);
}

#[test]
fn check_inside_of_a_traced_command_stores_no_recorded_result_and_says_it_once() {
	const WARNING: &str = "cannot trace what a check reads, another tracer already watches this process: no result with input = \"recorded\" is stored";
	let mut project = Project::new(&format!(
		"{RECORDED}\n{second}",
		second = RECORDED.replace("check.a", "check.b")
	));
	project.tool("tool", "echo run >>\"$top/tool.log\"");
	project.trace_each_run();

	for turn in 1..=2 {
		let shown = project.shown(&FULL);
		assert_eq!(
			shown,
			format!("warning: {WARNING}\nOK 2|0/2 TIME\nexit Some(0)\n")
		);
		assert_eq!(project.line_count("tool.log"), turn * 2);
	}
	let plan = project.shown(&["run", "plan", "full"]);
	assert!(plan.contains(&format!("warning: {WARNING}\n")), "{plan}");
}

#[test]
fn traced_check_says_itself_that_it_wrote_a_tracked_file() {
	let project = project("echo changed >notes.md");
	let shown = project.shown(&FULL);

	assert!(
		shown.contains("it changed notes.md, which git tracks"),
		"{shown}"
	);
	assert_eq!(project.line_count("tool.log"), 1);
}

#[test]
fn file_that_somebody_saves_beside_a_traced_check_costs_no_second_run() {
	let project = gated_project(
		"[check.a]\ncommand = [\"gated\"]\ninput = \"recorded\"\n",
		"",
	);
	let captured = when_changed(&project, &FULL, 1, &saved_note(&project));

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(project.line_count("gated.log"), 1);
}
