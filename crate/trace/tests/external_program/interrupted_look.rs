use trace::{Changed, Cut};

use crate::project::Project;
use crate::rare_way::project;

const FEW_ROUNDS: usize = 3;
const FORBIDDEN: i32 = 1;
const GATE: &str = "trap : USR1; (for one in {1..30}; do kill -USR1 $$; done) & for one in {1..20}; do [ -e forbidden ] || { echo nothing forbidden; exit 0; }; done; exit 1";
const HAS_LOST_A_LOOK: i32 = 7;
const ROUND_COUNT: usize = 25;

#[test]
fn look_that_a_signal_took_away_is_told() {
	let (project, program) = project();
	for _ in 0..FEW_ROUNDS {
		let captured = project.watched_program(&program, &["interrupted"]);
		assert_eq!(captured.code, Some(HAS_LOST_A_LOOK), "{captured:?}");
		assert_eq!(project.report().changed_list, [Changed::Signal]);
	}
}

#[test]
fn part_that_lost_a_look_is_not_complete() {
	let (project, program) = project();
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, Cut::default()),
		&program,
		&["interrupted"],
	);
	assert_eq!(captured.code, Some(HAS_LOST_A_LOOK), "{captured:?}");
	assert_eq!(report.part_list.len(), 1);
	assert!(!report.part_list[0].is_complete());
	assert!(report.part_list[0].look_map.is_empty());
}

#[test]
fn look_that_goes_on_after_a_signal_is_not_lost() {
	let (project, program) = project();
	let captured = project.watched_program(&program, &["interrupted, goes on"]);
	assert!(captured.passed(), "{captured:?}");
	assert_eq!(project.report().changed_list, []);
}

#[test]
fn wrong_pass_after_a_signal_is_told() {
	let project = Project::with_supervisor();
	project.write("forbidden", "");
	for _ in 0..ROUND_COUNT {
		let captured = project.watched(&["-c", GATE]);
		let report = project.report();
		assert!(
			captured.code == Some(FORBIDDEN) || report.changed_list == [Changed::Signal],
			"{captured:?} {report:?}"
		);
	}
}

#[test]
fn command_without_a_signal_is_whole() {
	let project = Project::with_supervisor();
	project.write("input", "good\n");
	for script in [
		"cat input; cat input | cat; (cat input); [ -e gone ] || :",
		"cat input & wait; exec cat input",
	] {
		assert!(project.watched(&["-c", script]).passed());
		assert_eq!(project.report().changed_list, [], "{script}");
	}
}

#[test]
fn process_that_ends_under_signals_ends_as_it_wants() {
	let (project, program) = project();
	let captured = project.watched_program(&program, &["ended under signals"]);
	assert!(captured.passed(), "{captured:?}");
}

#[test]
fn signal_to_the_whole_group_loses_nothing() {
	let project = Project::with_supervisor();
	let captured = project.watched(&["-c", "trap : TERM; kill -TERM 0; [ -e gone ]; exit 0"]);
	assert!(captured.passed(), "{captured:?}");
	assert_eq!(project.report().changed_list, []);
}
