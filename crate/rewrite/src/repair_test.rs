use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use capture::{Captured, StepEnd};
use clock::ManualClock;
use futures::executor::block_on;
use jiff::Timestamp;
use policy::Policy;

use crate::test_support::answer::{exit, printed};
use crate::test_support::format_case::{FormatCase, file_list};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;
use crate::{
	Applied, FormatRequest, PolicyTask, Repair, RepairRequest, Unsettled, UnsettledCause, repair,
};

fn repaired(
	project: &Project,
	step: &ScriptedStep<'_>,
	case_list: &[FormatCase],
	policy_list: &[PolicyTask],
	path_list: &[&str],
) -> Repair {
	let reader = project.reader();
	let subject_list = file_list(path_list);
	let clock = ManualClock::at(Timestamp::UNIX_EPOCH);
	let run = |format_list: &[FormatRequest<'_>]| {
		block_on(repair(&RepairRequest {
			clock: &clock,
			format_list,
			held_map: &BTreeMap::new(),
			policy_list,
			reader: &reader,
			thread_count: 2,
		}))
	};
	match case_list {
		[] => run(&[]),
		[only] => only.requested(project, step, &reader, &subject_list, |first| {
			run(&[*first])
		}),
		[first_case, second_case, ..] => {
			first_case.requested(project, step, &reader, &subject_list, |first| {
				second_case.requested(project, step, &reader, &subject_list, |second| {
					run(&[*first, *second])
				})
			})
		}
	}
}

fn stdin(name: &str) -> FormatCase {
	FormatCase::stdin(&[name]).named(name)
}

fn tool_list<'test>() -> ScriptedStep<'test> {
	ScriptedStep::new(|call| {
		let text = String::from_utf8_lossy(call.stdin()).into_owned();
		match call.argv()[0].to_str() {
			Some("crash") => StepEnd::Ran(Captured::default()),
			Some("cut") => printed(text.replace("last\n", "")),
			Some("grow") => printed(format!("{text}more\n")),
			Some("half") if text.starts_with("half") => exit(1, "unexpected end"),
			Some("half") => printed("half"),
			Some("short") => printed("short\n"),
			Some("slow") if text.starts_with("half") => StepEnd::TimedOut(Captured::default()),
			Some("space") => printed(text.replace('\t', "  ")),
			Some("stop") => StepEnd::Stopped,
			Some("strict") if text.contains("half") => exit(1, "refused"),
			Some("tab") => printed(text.replace("  ", "\t")),
			Some("twice") if text.starts_with("aa") => printed(text.replacen("aa", "a", 1)),
			Some("upper") => printed(text.to_uppercase()),
			_ => printed(text),
		}
	})
}

fn unsettled(cause: UnsettledCause, name_list: &[&str]) -> Unsettled {
	Unsettled {
		cause,
		name_list: name_list.iter().map(|name| (*name).to_owned()).collect(),
		path: "a".into(),
	}
}

#[test]
fn policies_and_formatters_of_1_file_give_1_change() {
	let project = Project::new(&[("a", "\ta \nb"), ("b", "B\n")]);
	let policy_list = [Policy::TrailingSpace, Policy::FinalNewline].map(|policy| PolicyTask {
		path_list: vec![PathBuf::from("a"), PathBuf::from("b")],
		policy,
		state_map: BTreeMap::new(),
	});

	let repair = repaired(
		&project,
		&tool_list(),
		&[stdin("space"), stdin("upper")],
		&policy_list,
		&["a", "b"],
	);

	assert_eq!(repair.change_list.len(), 1);
	assert_eq!(repair.change_list[0].judged, b"\ta \nb");
	assert_eq!(repair.change_list[0].content, b"  A\nB\n");
	assert_eq!(repair.unsettled_list, []);
	assert_eq!(
		repair.change_list[0].apply(project.place()).unwrap(),
		Applied::Written
	);
}

#[test]
fn formatters_that_undo_each_other_end_and_the_file_stays() {
	let project = Project::new(&[("a", "\ta\n")]);
	let step = tool_list();

	let repair = repaired(
		&project,
		&step,
		&[stdin("space"), stdin("tab")],
		&[],
		&["a"],
	);

	let expected = unsettled(UnsettledCause::Endless, &["space", "tab"]);
	assert_eq!(
		expected.message(),
		"not repaired: space, tab undo each other at every run"
	);
	assert_eq!(repair.unsettled_list, [expected]);
	assert_eq!(repair.change_list, []);
	assert_eq!(step.count(), 10);
}

#[test]
fn formatter_that_never_settles_ends_and_the_file_stays() {
	let project = Project::new(&[("a", "a\n")]);

	let repair = repaired(&project, &tool_list(), &[stdin("grow")], &[], &["a"]);

	let expected = unsettled(UnsettledCause::Endless, &["grow"]);
	assert_eq!(
		expected.message(),
		"not repaired: grow changes its own result at every run"
	);
	assert_eq!(repair.unsettled_list, [expected]);
	assert_eq!(repair.change_list, []);
}

#[test]
fn formatter_that_needs_more_than_1_run_gives_its_last_result() {
	let project = Project::new(&[("a", "aaab\n")]);

	let repair = repaired(&project, &tool_list(), &[stdin("twice")], &[], &["a"]);

	assert_eq!(repair.change_list[0].content, b"ab\n");
	assert_eq!(repair.change_list[0].judged, b"aaab\n");
}

#[test]
fn half_a_file_that_the_tool_itself_refuses_is_never_written() {
	for name_list in [["half", "same"], ["same", "half"]] {
		let project = Project::new(&[("a", "whole content\n")]);

		let repair = repaired(&project, &tool_list(), &name_list.map(stdin), &[], &["a"]);

		assert_eq!(repair.change_list, []);
		assert_eq!(
			repair.unsettled_list,
			[unsettled(UnsettledCause::Refused, &["half"])]
		);
	}
}

#[test]
fn result_refused_by_the_next_formatter_is_never_written() {
	let project = Project::new(&[("a", "whole content\n")]);

	for next in ["strict", "slow"] {
		let repair = repaired(
			&project,
			&tool_list(),
			&[stdin("half"), stdin(next)],
			&[],
			&["a"],
		);

		assert_eq!(repair.change_list, []);
		assert!(
			repair.unsettled_list[0]
				.name_list
				.contains(&next.to_owned())
		);
		assert_eq!(repair.unsettled_list[0].cause, UnsettledCause::Refused);
	}
}

#[test]
fn file_a_formatter_never_understood_is_still_repaired_by_the_others() {
	for unable in ["strict", "crash"] {
		let project = Project::new(&[("a", "\thalf\n")]);
		let step = tool_list();

		let repair = repaired(
			&project,
			&step,
			&[stdin("space"), stdin(unable)],
			&[],
			&["a"],
		);

		assert_eq!(repair.change_list[0].content, b"  half\n", "{unable}");
		assert_eq!(repair.unsettled_list, []);
	}
}

#[test]
fn result_that_lost_most_of_the_file_is_never_written() {
	let long = "a line of work\n".repeat(20);
	let project = Project::new(&[("a", &long)]);

	let repair = repaired(&project, &tool_list(), &[stdin("short")], &[], &["a"]);

	let expected = unsettled(UnsettledCause::Lossy, &["short"]);
	assert_eq!(
		expected.message(),
		"not repaired: content is lost after short"
	);
	assert_eq!(repair.unsettled_list, [expected]);
	assert_eq!(repair.change_list, []);
}

#[test]
fn result_without_the_end_of_a_small_file_is_never_written() {
	let project = Project::new(&[("a", "first\nlast\n")]);

	let repair = repaired(&project, &tool_list(), &[stdin("cut")], &[], &["a"]);

	assert_eq!(repair.change_list, []);
	assert_eq!(
		repair.unsettled_list,
		[unsettled(UnsettledCause::Lossy, &["cut"])]
	);
}

#[test]
fn stop_gives_no_change_at_all() {
	let project = Project::new(&[("a", "\ta\n")]);

	let repair = repaired(
		&project,
		&tool_list(),
		&[stdin("space"), stdin("stop")],
		&[],
		&["a"],
	);

	assert!(repair.is_stopped);
	assert_eq!(repair.change_list, []);
}

#[test]
fn project_in_order_costs_1_run_and_changes_nothing() {
	let project = Project::new(&[("a", "A\n")]);
	let step = tool_list();

	let repair = repaired(&project, &step, &[stdin("upper")], &[], &["a"]);

	assert_eq!(repair, Repair::default());
	assert_eq!(step.count(), 1);
	assert_eq!(project.name_list(""), [Path::new("a")]);
}

#[test]
fn edit_made_during_the_repair_survives_it() {
	let project = Project::new(&[("a", "a\n")]);
	let step = ScriptedStep::new(|call| {
		project.write("a", "mine\n");
		printed(call.stdin().to_ascii_uppercase())
	});

	let repair = repaired(&project, &step, &[stdin("upper")], &[], &["a"]);

	assert_eq!(repair.change_list[0].judged, b"a\n");
	assert_eq!(
		repair.change_list[0].apply(project.place()).unwrap(),
		Applied::Moved
	);
	assert_eq!(project.read("a"), b"mine\n");
}
