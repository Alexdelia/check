use crate::gate::FULL;
use crate::project::Project;
use crate::ring_tool::add_ring_tool;
use crate::when_watched::when_watched;

const PASSED: &str = "OK 1|0/1 TIME\nexit Some(0)\n";

fn project(body: &str) -> Project {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\ninput = \"recorded\"\n");
	add_ring_tool(&project);
	project.tool(
		"tool",
		&format!("echo run >>\"$top/tool.log\"\nread -r word <word.txt\nring || exit 3\n{body}"),
	);
	project.write("word.txt", "one\n");
	project.commit("files");
	project
}

fn run_count(project: &Project, argument_list: &[&str]) -> (usize, bool) {
	let before = project.line_count("tool.log");
	let is_passed = project.check(argument_list).passed();
	(
		project.line_count("tool.log").saturating_sub(before),
		is_passed,
	)
}

#[test]
fn pass_with_a_refused_ring_is_confirmed_once_without_a_trace_and_stored() {
	let project = project("[ \"$word\" != bad ]");
	assert_eq!(project.shown(&FULL), PASSED);
	assert_eq!(project.line_count("tool.log"), 2);
	assert_eq!(run_count(&project, &FULL), (0, true));

	project.write("word.txt", "two\n");
	assert_eq!(run_count(&project, &FULL), (1, true));
	project.write("word.txt", "bad\n");
	assert_eq!(run_count(&project, &FULL), (1, false));
}

#[test]
fn pass_that_needs_the_refusal_of_the_ring_is_no_pass() {
	let project = project(&when_watched());
	for _ in 0_i32..2_i32 {
		assert_eq!(run_count(&project, &FULL), (2, false));
	}
	assert_eq!(run_count(&project, &FULL), (1, false));
}

#[test]
fn failure_with_a_refused_ring_is_confirmed_once_for_its_text() {
	let project = project("echo \"wrong: $word\"; exit 1");
	assert_eq!(run_count(&project, &FULL), (2, false));
	assert_eq!(run_count(&project, &FULL), (1, false));
	project.write("word.txt", "two\n");
	assert_eq!(run_count(&project, &FULL), (2, false));
}

#[test]
fn failure_by_chance_does_not_make_a_check_untraceable() {
	let project = project("[ -e \"$top/known\" ] || { : >\"$top/known\"; exit 1; }");
	let shown = project.shown(&FULL);
	assert!(
		shown.starts_with(
			"warning: a: it failed when io_uring was refused to ring, and not without a trace: result not stored\n"
		),
		"{shown}"
	);
	assert_eq!(run_count(&project, &FULL), (2, true));
	assert_eq!(run_count(&project, &FULL), (0, true));
}
