use std::collections::BTreeMap;

use jiff::ToSpan as _;

use crate::test_support::{NOW, Scratch, key};
use crate::{RunRecord, SharedEnd, SharedState};

fn record(passed: bool) -> RunRecord {
	RunRecord {
		input_map: BTreeMap::from([("src/a.rs".to_owned(), "1a2b".to_owned())]),
		part_map: BTreeMap::from([("program".to_owned(), "3c".to_owned())]),
		passed,
	}
}

#[test]
fn only_the_last_run_of_a_work_is_kept() {
	let scratch = Scratch::new();
	let work = key("work");
	assert_eq!(scratch.store().last_run(&work).unwrap(), None);
	scratch
		.store()
		.keep_run(&work, &record(false), NOW)
		.unwrap();
	scratch.store().keep_run(&work, &record(true), NOW).unwrap();
	assert_eq!(scratch.store().last_run(&work).unwrap(), Some(record(true)));
	assert_eq!(scratch.store().last_run(&key("other")).unwrap(), None);
}

#[test]
fn an_end_is_shared_with_those_who_waited_for_it() {
	let scratch = Scratch::new();
	let flight = key("flight");
	let end = SharedEnd {
		ended: NOW,
		finding_list: Vec::new(),
		state: SharedState::Broken("exit 3".to_owned()),
		text: "crashed".to_owned(),
	};
	let since = |begun| scratch.store().end_since(&flight, begun, NOW).unwrap();
	assert_eq!(since(NOW), None);
	scratch.store().keep_end(&flight, &end).unwrap();
	assert_eq!(since(NOW - 1_i32.second()), Some(end.clone()));
	assert_eq!(since(NOW), Some(end));
	assert_eq!(since(NOW + 1_i32.second()), None);
}

#[test]
fn identities_do_not_share_a_verdict() {
	let scratch = Scratch::new();
	scratch.memory().keep_pass(&[key("a")], NOW).unwrap();
	let other = scratch.store().memory(&key("other"), None).unwrap();
	assert_eq!(
		other.recall(&key("a"), NOW).unwrap(),
		crate::Recall::Unknown
	);
	assert!(scratch.store().store().root().ends_with("cache"));
}
