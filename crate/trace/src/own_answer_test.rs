use std::fs;
use std::path::Path;

use crate::test_support::Sandbox;
use crate::{Access, RecordedInput};

fn holds(sandbox: &Sandbox, recorded: &RecordedInput) -> bool {
	sandbox.difference(recorded).is_none()
}

#[test]
fn file_the_run_left_holds_as_it_is_or_gone() {
	let sandbox = Sandbox::new();
	sandbox.write("cache", "good");
	let recorded = sandbox.record_with_output(&[("cache", Access::Absent)], &["cache"]);
	assert!(recorded.touches(Path::new("cache")));
	assert!(holds(&sandbox, &recorded));
	sandbox.write("cache", "bad");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("cache"));
	sandbox.remove("cache");
	assert!(holds(&sandbox, &recorded));
}

#[test]
fn file_the_run_made_and_removed_must_stay_absent() {
	let sandbox = Sandbox::new();
	let recorded = sandbox.record_with_output(&[("lock", Access::Absent)], &["lock"]);
	assert!(holds(&sandbox, &recorded));
	sandbox.write("lock", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("lock"));
}

#[test]
fn folder_the_run_left_holds_with_its_own_entries_only() {
	let sandbox = Sandbox::new();
	sandbox.write("made/a", "1");
	let recorded = sandbox.record_with_output(
		&[("made", Access::Absent), ("made/a", Access::Absent)],
		&["made", "made/a"],
	);
	assert!(holds(&sandbox, &recorded));
	assert!(recorded.touches(Path::new("made/b")));
	sandbox.write("made/b", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("made"));
	sandbox.remove("made/b");
	sandbox.write("made/a", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("made/a"));
	fs::remove_dir_all(sandbox.path("made")).unwrap();
	assert!(holds(&sandbox, &recorded));
}

#[test]
fn inside_of_a_folder_that_is_gone_is_said_once() {
	let sandbox = Sandbox::new();
	let recorded = sandbox.record_with_output(
		&[
			("draft", Access::Absent),
			("draft/a", Access::Absent),
			("draft/b/c", Access::Absent),
			("draft.old", Access::Absent),
		],
		&["draft", "draft/a"],
	);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[
			("draft".to_owned(), Access::Absent),
			("draft.old".to_owned(), Access::Absent),
		]
	);
	assert!(recorded.touches(Path::new("draft/b/c")));
}

#[test]
fn file_made_under_another_name_is_the_answer_too() {
	let sandbox = Sandbox::new();
	sandbox.write("real/a", "1");
	sandbox.link("real", "link");
	let recorded = sandbox.record_with_output(&[("link/a", Access::Absent)], &["real/a"]);
	assert!(holds(&sandbox, &recorded));
	sandbox.write("real/a", "2");
	assert!(!holds(&sandbox, &recorded));
	sandbox.remove("real/a");
	assert!(holds(&sandbox, &recorded));
}

#[test]
fn link_the_run_left_holds_until_it_leads_elsewhere() {
	let sandbox = Sandbox::new();
	sandbox.folder("one");
	sandbox.folder("two");
	sandbox.link("one", "link");
	let recorded = sandbox.record_with_output(&[("link", Access::Absent)], &["link"]);
	sandbox.write("one/new", "");
	assert!(holds(&sandbox, &recorded));
	sandbox.link("two", "link");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("link"));
}

#[test]
fn answer_survives_its_text() {
	let sandbox = Sandbox::new();
	sandbox.write("cache", "good");
	let recorded = sandbox.record_with_output(&[("cache", Access::Absent)], &["cache"]);
	let text = serde_json::to_string(&recorded).unwrap();
	assert_eq!(
		serde_json::from_str::<RecordedInput>(&text).unwrap(),
		recorded
	);
}

#[test]
fn entry_that_may_have_been_there_before_the_run_counts() {
	let sandbox = Sandbox::new();
	sandbox.write("listed/a", "");
	sandbox.write("listed/out", "");
	let recorded = sandbox.record_unproven(&[("listed", Access::List)], &["listed/out"]);
	assert!(recorded.touches(Path::new("listed/out")));
	sandbox.remove("listed/out");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("listed"));
}

#[test]
fn file_the_run_made_anew_holds_as_it_was_left_not_as_it_was_judged() {
	let mut sandbox = Sandbox::new();
	sandbox.write("report", "left");
	sandbox.track("report", "judged");
	let recorded = sandbox.record_with_output(&[("report", Access::Stat)], &["report"]);
	sandbox.track("report", "other");
	assert!(holds(&sandbox, &recorded));
	sandbox.write("report", "edited");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("report"));
}
