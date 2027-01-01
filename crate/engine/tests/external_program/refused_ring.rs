use crate::gate::FULL;
use crate::project::Project;
use crate::ring_tool::add_ring_tool;
use crate::when_watched::when_watched;

const IS_GOOD: &str = "read -r word <word.txt; [ \"$word\" != bad ]";

fn project(body: &str) -> Project {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\ninput = \"recorded\"\n");
	add_ring_tool(&project);
	project.tool(
		"tool",
		&format!("echo run >>\"$top/tool.log\"\nring || exit 3\n{body}"),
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
fn every_pass_with_a_refused_ring_is_confirmed_without_a_trace_and_stored() {
	let project = project(IS_GOOD);
	assert_eq!(project.shown(&FULL), "OK 1|0/1 TIME\nexit Some(0)\n");
	assert_eq!(project.line_count("tool.log"), 2);
	assert_eq!(run_count(&project, &FULL), (0, true));
	project.write("word.txt", "two\n");
	assert_eq!(run_count(&project, &FULL), (2, true));
	project.write("word.txt", "bad\n");
	assert_eq!(run_count(&project, &FULL), (2, false));
}

#[test]
fn check_that_skips_itself_without_a_ring_fails_when_its_input_turns_bad() {
	let project = project(&format!(
		"if {watched}; then exit 0; fi\n{IS_GOOD}",
		watched = when_watched()
	));
	assert_eq!(run_count(&project, &FULL), (2, true));
	assert_eq!(run_count(&project, &FULL), (0, true));
	project.write("word.txt", "bad\n");
	assert_eq!(run_count(&project, &FULL), (2, false));
	assert!(!run_count(&project, &FULL).1);
}

#[test]
fn check_that_fails_without_a_ring_passes_when_its_input_is_repaired() {
	let project = project(&format!(
		"{IS_GOOD} && ! {watched} && exit 0; echo '1 test failed'; exit 1",
		watched = when_watched()
	));
	project.write("word.txt", "bad\n");
	for _ in 0_i32..2_i32 {
		assert_eq!(run_count(&project, &FULL), (2, false));
	}
	project.write("word.txt", "good\n");
	for _ in 0_i32..2_i32 {
		assert!(run_count(&project, &FULL).1);
	}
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
