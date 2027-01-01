use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use finding::{Finding, LeftOut};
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
		left_out: LeftOut::default(),
		limit: None,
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
fn repair_is_tried_once_per_check_and_findings_in_any_order() {
	let scratch = Scratch::new();
	let finding_list = [
		Finding::error("one").at("a.rs"),
		Finding::error("two").at("b.rs"),
	];
	let is_tried = |identity: &str, list: &[Finding]| {
		scratch
			.store()
			.is_repair_tried(&key(identity), list, NOW)
			.unwrap()
	};
	assert!(!is_tried("a", &finding_list));
	scratch
		.store()
		.keep_tried_repair(&key("a"), &finding_list)
		.unwrap();
	let [one, two] = finding_list.clone();
	assert!(is_tried("a", &[two, one.clone()]));
	assert!(!is_tried("a", &[one]));
	assert!(!is_tried("b", &finding_list));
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

#[test]
fn time_out_holds_only_for_a_run_that_waits_no_longer() {
	let limited = |limit: Option<Duration>| SharedEnd {
		ended: NOW,
		finding_list: Vec::new(),
		left_out: LeftOut::default(),
		limit,
		state: SharedState::Broken("timed out after 2s".to_owned()),
		text: String::new(),
	};
	let end = limited(Some(Duration::from_secs(2)));

	assert!(end.holds_for(Duration::from_secs(1)));
	assert!(end.holds_for(Duration::from_secs(2)));
	assert!(!end.holds_for(Duration::from_secs(3)));
	assert!(limited(None).holds_for(Duration::from_secs(3)));
}

#[test]
fn path_set_comes_back_whole_with_the_root_in_it() {
	let scratch = Scratch::new();
	for path_set in [
		BTreeSet::new(),
		BTreeSet::from(["", "part/a b"].map(PathBuf::from)),
	] {
		scratch
			.store()
			.keep_path_set(&key("folder"), &path_set)
			.unwrap();
		assert_eq!(
			scratch.store().path_set(&key("folder"), NOW).unwrap(),
			Some(path_set)
		);
	}
}
