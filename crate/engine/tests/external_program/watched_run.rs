use insta::assert_snapshot;

use crate::gate::{FULL, WHOLE, gated_project, saved_note, when_changed};
use crate::when_watched::when_watched;

const SHORT: [&str; 4] = ["run", "full", "--timeout", "1500"];
const WARNING: &str = "notes.md changed during the run, maybe by the check: result not stored";

#[test]
fn pass_is_kept_when_the_watched_run_is_slower_than_the_time_limit() {
	let project = gated_project(
		WHOLE,
		&format!("if {watched}; then sleep 1.8; fi", watched = when_watched()),
	);
	let captured = when_changed(&project, &SHORT, 1, &saved_note(&project));

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn pass_counts_and_is_not_stored_when_the_check_fails_only_when_watched() {
	let project = gated_project(WHOLE, &format!("! {watched}", watched = when_watched()));
	let captured = when_changed(&project, &FULL, 1, &saved_note(&project));

	assert_snapshot!("red_when_watched", project.masked(&captured));
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 3);
}

#[test]
fn check_that_fails_only_when_watched_is_judged_without_a_witness() {
	let project = gated_project(WHOLE, &format!("! {watched}", watched = when_watched()));
	let captured = when_changed(&project, &FULL, 1, &|_| {
		project.write("a.txt", "other\n");
		project.write("a.txt", "a\n");
	});

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(project.line_count("gated.log"), 3);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 3);
}

#[test]
fn input_that_moves_while_the_check_is_watched_changes_no_pass_and_nothing_is_stored() {
	let project = gated_project(WHOLE, "");
	let captured = when_changed(&project, &FULL, 2, &|turn| {
		if turn == 0 {
			project.write("notes.md", "saved\n");
		} else {
			project.write("a.txt", "edited\n");
		}
	});

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert!(project.masked(&captured).contains(WARNING), "{captured:?}");
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn check_that_is_too_slow_only_when_watched_is_judged_without_a_witness() {
	let project = gated_project(
		WHOLE,
		&format!("if {watched}; then sleep 1.8; fi", watched = when_watched()),
	);
	let captured = when_changed(&project, &SHORT, 1, &|_| {
		project.write("a.txt", "other\n");
		project.write("a.txt", "a\n");
	});

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(project.line_count("gated.log"), 3);
}
