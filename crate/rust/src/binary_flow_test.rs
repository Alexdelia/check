use std::iter;

use crate::binary_flow::BinaryFlow;
use crate::selection::{Choice, Reason};
use crate::test_support::{key, sample_binary, test_log};

fn arrived_count(id_list: &[&str], log: &str) -> usize {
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
	let (flow, mut arrived) = BinaryFlow::new(&selected_list);
	for line in log.lines() {
		flow.add_line(line);
	}
	flow.close();
	iter::from_fn(|| arrived.try_recv().ok()).count()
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
