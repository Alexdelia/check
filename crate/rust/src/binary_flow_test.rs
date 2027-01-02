use std::iter;

use futures::channel::mpsc::UnboundedReceiver;

use crate::binary_flow::BinaryFlow;
use crate::selection::{Choice, Reason};
use crate::test_event::TestGroup;
use crate::test_support::{Project, key, sample_binary, test_log};

fn arrived_count(id_list: &[&str], log: &str) -> usize {
	with_flow(&Project::new(), id_list, |flow, mut arrived| {
		for line in log.lines() {
			flow.add_line(line);
		}
		flow.close();
		iter::from_fn(|| arrived.try_recv().ok()).count()
	})
}

fn with_flow<T>(
	project: &Project,
	id_list: &[&str],
	action: impl FnOnce(&BinaryFlow<'_>, UnboundedReceiver<&Choice<'_>>) -> T,
) -> T {
	let binary_list: Vec<_> = id_list.iter().map(|id| sample_binary(id)).collect();
	let choice_list: Vec<Choice<'_>> = binary_list
		.iter()
		.map(|binary| Choice {
			binary,
			key: key("one"),
			reason: Reason::NotSeen,
		})
		.collect();
	let selected_list: Vec<&Choice<'_>> = choice_list.iter().collect();
	project.with_request(|request| {
		let (flow, arrived) = BinaryFlow::new(&selected_list, request);
		action(&flow, arrived)
	})
}

#[test]
fn end_after_the_stop_says_nothing() {
	let project = Project::new();
	let log = test_log("one", "one", &[("ok", ""), ("failed", "")]);
	let line_list: Vec<&str> = log.lines().collect();
	with_flow(&project, &["one"], |flow, _| {
		flow.add_line(line_list[0]);
		flow.add_line(line_list[1]);
		project.is_stopped.set(true);
		flow.add_line(line_list[2]);
		assert_eq!(flow.sum(TestGroup::ran), 1);
		assert_eq!(flow.sum(TestGroup::failed), 0);
	});
}

#[test]
fn only_a_binary_that_passed_whole_is_kept() {
	let passed = test_log("one", "one", &[("ok", ""), ("ok", ""), ("ignored", "")]);
	let open = test_log("two", "run", &[("ok", ""), ("ok", "")]);
	let (open_suite, _) = open.split_once("t1").unwrap();
	with_flow(&Project::new(), &["one", "two::run"], |flow, _| {
		passed.lines().for_each(|line| flow.add_line(line));
		assert_eq!(flow.expected(), None);
		open_suite.lines().for_each(|line| flow.add_line(line));
		assert_eq!(flow.sum(TestGroup::ran), 3);
		assert_eq!(flow.sum(TestGroup::kept), 2);
		assert_eq!(flow.expected(), Some(4));
	});
}

#[test]
fn binary_arrives_once_its_last_test_passed() {
	let passed = test_log("one", "one", &[("ok", ""), ("ignored", "")]);
	let (cut, _) = passed.trim_end().rsplit_once('\n').unwrap();
	assert_eq!(arrived_count(&["one"], &passed), 1);
	assert_eq!(arrived_count(&["one"], cut), 0);
	let failed = test_log("one", "one", &[("ok", ""), ("failed", "")]);
	assert_eq!(arrived_count(&["one"], &failed), 0);
}

#[test]
fn library_that_passed_says_nothing_of_the_program_of_the_same_name() {
	let library = test_log("one", "one", &[("ok", "")]);
	let program = library.replace(r#""kind":"lib""#, r#""kind":"bin""#);
	assert_eq!(arrived_count(&["one", "one"], &library), 0);
	assert_eq!(
		arrived_count(&["one", "one"], &format!("{library}{program}")),
		2
	);
}
