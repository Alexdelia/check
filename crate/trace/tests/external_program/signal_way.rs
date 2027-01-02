use trace::Changed;

use crate::project::Project;

const COMPILE: &str = "mkdir -p ignored && cc -pthread -o ignored/way ignored/way.c";
const COMES_BY_ITSELF_LIST: [&str; 2] = ["child", "urgent"];
const ENDED_COUNT: &str = "40";
const HAS_LOST_A_LOOK: i32 = 7;
const LOOK_COUNT: &str = "1500";
const SENT_LIST: [&str; 14] = [
	"alarm",
	"event",
	"file",
	"interrupt",
	"owner",
	"owner by call",
	"profile",
	"profile of a thread",
	"quit",
	"real time",
	"terminal",
	"terminate",
	"user",
	"virtual",
];
const SOURCE: &str = include_str!("../fixture/signal_way.c");

fn project() -> Project {
	let project = Project::with_supervisor();
	project.write("ignored/way.c", SOURCE);
	project.write("input", "good\n");
	assert!(project.passes(COMPILE));
	project
}

fn told(project: &Project, way: &str, flag: &str) -> (bool, Vec<Changed>) {
	let program = project.path("ignored/way");
	let captured = project.watched_program(&program, &[way, flag, LOOK_COUNT]);
	let has_lost = captured.code == Some(HAS_LOST_A_LOOK);
	assert!(has_lost || captured.passed(), "{way}: {captured:?}");
	(has_lost, project.report().changed_list)
}

fn each_lost_look_is_told(way_list: &[&str]) {
	let project = project();
	for way in way_list {
		let (has_lost, changed_list) = told(&project, way, "stops");
		assert!(!has_lost || changed_list == [Changed::Signal], "{way}");
	}
}

#[test]
fn look_lost_to_a_signal_that_comes_by_itself_is_told() {
	each_lost_look_is_told(&COMES_BY_ITSELF_LIST);
}

#[test]
fn look_lost_to_a_signal_that_was_sent_is_told() {
	each_lost_look_is_told(&SENT_LIST);
}

#[test]
fn signal_after_which_each_call_goes_on_loses_nothing() {
	let project = project();
	for way in COMES_BY_ITSELF_LIST.into_iter().chain([
		"alarm",
		"owner",
		"profile of a thread",
		"terminate",
		"user",
	]) {
		let (has_lost, changed_list) = told(&project, way, "goes on");
		assert!(!has_lost, "{way}");
		assert_eq!(changed_list, [], "{way}");
	}
}

#[test]
fn signal_handled_only_in_another_process_loses_nothing() {
	let project = project();
	let program = project.path("ignored/way");
	let captured = project.watched_program(&program, &["elsewhere", "stops", ENDED_COUNT]);
	assert!(captured.passed(), "{captured:?}");
	assert_eq!(project.report().changed_list, []);
}

#[test]
fn process_that_a_signal_ended_loses_nothing() {
	let project = project();
	let program = project.path("ignored/way");
	let captured = project.watched_program(&program, &["ended", "stops", ENDED_COUNT]);
	assert!(captured.passed(), "{captured:?}");
	assert_eq!(project.report().changed_list, []);
}
