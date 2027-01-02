use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use clock::ManualClock;
use jiff::Timestamp;
use policy::Policy;
use proptest::proptest;
use verdict::JudgeEnd;

use crate::test_support::format_case::{failed_list, file_list};
use crate::test_support::project::Project;
use crate::{Applied, PolicyRewrite, PolicyTask, Reader, judge_policy};

const THREAD_COUNT: usize = 4;

fn judged(reader: &Reader, task_list: &[PolicyTask]) -> Vec<PolicyRewrite> {
	judge_policy(
		task_list,
		reader,
		THREAD_COUNT,
		&ManualClock::at(Timestamp::UNIX_EPOCH),
	)
}

fn one_content(content: &str) -> Reader {
	let owned = content.as_bytes().to_vec();
	Arc::new(move |_| Ok(Some(owned.clone())))
}

fn task(policy: Policy, path_list: &[&str]) -> PolicyTask {
	PolicyTask {
		path_list: path_list.iter().map(PathBuf::from).collect(),
		policy,
		state_map: BTreeMap::new(),
	}
}

#[test]
fn every_task_has_its_own_result_in_the_asked_order() {
	let project = Project::new(&[("a", "a \n"), ("b", "b"), ("c", "c\n")]);

	let judged = judged(
		&project.reader(),
		&[
			task(Policy::FinalNewline, &["c", "b", "a"]),
			task(Policy::TrailingSpace, &["a", "c"]),
			task(Policy::MergeConflict, &[]),
		],
	);

	assert_eq!(judged.len(), 3);
	assert_eq!(
		failed_list(&judged[0].rewrite),
		["b:1: missing final newline"]
	);
	assert_eq!(
		judged[0].rewrite.judgment.passed_list,
		file_list(&["a", "c"])
	);
	assert_eq!(
		judged[0].rewrite.judgment.text,
		"b:1: missing final newline [final-newline]"
	);
	assert_eq!(judged[0].rewrite.change_list[0].content, b"b\n");
	assert!(judged[0].rewrite.judgment.failed_list[0].is_proven);
	assert_eq!(judged[1].rewrite.change_list[0].content, b"a\n");
	assert_eq!(judged[1].rewrite.judgment.passed_list, file_list(&["c"]));
	assert!(judged[2].rewrite.judgment.passed());
}

#[test]
fn file_is_read_once_for_all_policies() {
	let read_count = Arc::new(AtomicUsize::new(0));
	let counted = Arc::clone(&read_count);
	let reader: Reader = Arc::new(move |_| {
		assert!(counted.fetch_add(1, Ordering::Relaxed) < 2);
		Ok(Some(b"a\n".to_vec()))
	});

	let judged = judged(
		&reader,
		&[
			task(Policy::FinalNewline, &["a", "b", "a"]),
			task(Policy::TrailingSpace, &["a", "b"]),
			task(Policy::MergeConflict, &["b"]),
		],
	);

	assert_eq!(read_count.load(Ordering::Relaxed), 2);
	assert_eq!(
		judged[0].rewrite.judgment.passed_list,
		file_list(&["a", "b"])
	);
}

#[test]
fn unread_file_fails_without_a_proof() {
	let reader: Reader = Arc::new(|path| {
		if path == Path::new("gone") {
			Ok(None)
		} else {
			Err(ErrorKind::PermissionDenied.into())
		}
	});

	let judged = judged(
		&reader,
		&[
			task(Policy::FinalNewline, &["gone", "locked"]),
			task(Policy::NoUnsafe, &["locked"]),
		],
	);

	assert_eq!(
		failed_list(&judged[0].rewrite),
		[
			"gone: cannot read: it is not in the judged files",
			"locked: cannot read: permission denied"
		]
	);
	for result in judged {
		assert_eq!(result.rewrite.judgment.end, JudgeEnd::Judged);
		assert_eq!(result.rewrite.judgment.passed_list, []);
		assert_eq!(result.rewrite.change_list, []);
		assert!(
			result
				.rewrite
				.judgment
				.failed_list
				.iter()
				.all(|unit| !unit.is_proven)
		);
	}
}

#[test]
fn binary_file_is_only_judged_by_a_policy_on_any_content() {
	let judged = judged(
		&one_content("\0 \nno newline"),
		&[
			task(Policy::TrailingSpace, &["a"]),
			task(Policy::FinalNewline, &["a"]),
			task(Policy::LargeFile { limit: 3 }, &["a"]),
		],
	);

	assert!(judged[0].rewrite.judgment.passed());
	assert!(judged[1].rewrite.judgment.passed());
	assert_eq!(judged[2].rewrite.judgment.failed_list.len(), 1);
}

#[test]
fn repairs_of_1_file_are_chained_in_1_change_whatever_the_order() {
	for policy_list in [
		[Policy::TrailingSpace, Policy::FinalNewline],
		[Policy::FinalNewline, Policy::TrailingSpace],
	] {
		for content in ["a \nb", "a\n  \n", "a \n\n \n", " a\t"] {
			let project = Project::new(&[("a", content)]);
			let task_list = policy_list.clone().map(|policy| task(policy, &["a"]));

			let change_list: Vec<_> = judged(&project.reader(), &task_list)
				.into_iter()
				.flat_map(|result| result.rewrite.change_list)
				.collect();

			assert_eq!(change_list.len(), 1, "{content:?}");
			assert_eq!(change_list[0].judged, content.as_bytes());
			assert_eq!(
				change_list[0].apply(project.place()).unwrap(),
				Applied::Written
			);
			for result in judged(&project.reader(), &task_list) {
				assert!(result.rewrite.judgment.passed(), "{content:?}");
			}
		}
	}
}

#[test]
fn repair_belongs_to_the_policies_that_were_given_the_file() {
	let judged = judged(
		&one_content("a \nb"),
		&[
			task(Policy::TrailingSpace, &["a"]),
			task(Policy::FinalNewline, &["b"]),
		],
	);

	assert_eq!(judged[0].rewrite.change_list[0].content, b"a\nb");
	assert_eq!(judged[1].rewrite.change_list[0].content, b"a \nb\n");
}

#[test]
fn time_is_the_one_spent_inside_the_policy() {
	let clock = Arc::new(ManualClock::at(Timestamp::UNIX_EPOCH));
	let reading = Arc::clone(&clock);
	let reader: Reader = Arc::new(move |_| {
		reading.advance(Duration::from_secs(1));
		Ok(Some(b"a\n".to_vec()))
	});

	let judged = judge_policy(
		&[task(Policy::FinalNewline, &["a", "b"])],
		&reader,
		0,
		&*clock,
	);

	assert_eq!(judged[0].duration, Duration::ZERO);
	assert_eq!(judged[0].rewrite.judgment.passed_list.len(), 2);
}

proptest! {
	#[test]
	fn chained_repair_only_drops_blanks(content in "[a \t\r\n]{0,16}") {
		let visible = |text: &[u8]| {
			text.iter()
				.filter(|byte| !byte.is_ascii_whitespace())
				.count()
		};
		let change_list: Vec<_> = judged(
			&one_content(&content),
			&[
				task(Policy::FinalNewline, &["a.md"]),
				task(Policy::TrailingSpace, &["a.md"]),
			],
		)
		.into_iter()
		.flat_map(|result| result.rewrite.change_list)
		.collect();
		assert!(change_list.len() < 2);
		for change in change_list {
			assert_eq!(visible(&change.content), visible(content.as_bytes()));
		}
	}
}
