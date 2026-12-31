use crate::project::Project;

const COMPILE: &str = "ln -s real dangling; ln -s old current; ln -s new next; cc -pthread -o ignored/race ignored/race.c";
const DELAY_LIST: [&str; 8] = [
	"0", "2000", "5000", "10000", "20000", "30000", "50000", "80000",
];
const READ_NEW: i32 = 8;
const READ_NOTHING: i32 = 0;
const READ_OLD: i32 = 7;
const ROUND_COUNT: usize = 4;
const SOURCE: &str = include_str!("../fixture/thread_race.c");

fn hides(project: &Project, way: &str, delay: &str, input_of: impl Fn(i32) -> &'static str) {
	project.write("state", "old\n");
	let program = project.path("ignored/race");
	let captured = project.watched_program(&program, &[way, delay]);
	let code = captured.code.unwrap();
	assert!([READ_NEW, READ_NOTHING, READ_OLD].contains(&code));
	let trace = project.report().trace.unwrap();
	let input = input_of(code);
	if code == READ_NOTHING || input.is_empty() {
		return;
	}
	if let Ok(recorded) = project.try_recorded(&trace) {
		let text = if code == READ_NEW { "new\n" } else { "old\n" };
		project.write(input, "other\n");
		let difference = project.difference(&recorded);
		project.write(input, text);
		assert!(difference.is_some(), "{way} {delay} {code}: {trace:?}");
	}
}

fn never_hides(way: &str, input_of: impl Fn(i32) -> &'static str) {
	let project = Project::with_supervisor();
	project.write("ignored/race.c", SOURCE);
	project.write("stage/input", "new\n");
	project.write("new/input", "new\n");
	project.write("old/input", "old\n");
	assert!(project.passes(COMPILE));
	for delay in DELAY_LIST.repeat(ROUND_COUNT) {
		hides(&project, way, delay, &input_of);
	}
}

const fn old_or_new(code: i32) -> &'static str {
	if code == READ_NEW {
		"new/input"
	} else {
		"old/input"
	}
}

const fn old_state(code: i32) -> &'static str {
	if code == READ_OLD { "state" } else { "" }
}

#[test]
fn folder_moved_behind_a_link_by_another_thread_hides_nothing() {
	never_hides("folder moved", |_| "stage/input");
}

#[test]
fn link_replaced_by_another_thread_hides_nothing() {
	never_hides("link replaced", old_or_new);
}

#[test]
fn link_doubled_by_another_thread_hides_nothing() {
	never_hides("link doubled", old_or_new);
}

#[test]
fn file_replaced_by_another_thread_hides_nothing() {
	never_hides("file replaced", old_state);
}

#[test]
fn file_removed_by_another_thread_hides_nothing() {
	never_hides("file removed", old_state);
}

#[test]
fn file_emptied_by_another_thread_hides_nothing() {
	never_hides("file emptied", old_state);
}
