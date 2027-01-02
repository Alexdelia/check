use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::test_support::key;
use crate::{Breakage, FailedUnit, Failure, JudgeEnd, JudgeProgress, Judgment, Subject, UnitEnd};

fn judgment(end: JudgeEnd, failed_list: Vec<FailedUnit>) -> Judgment {
	Judgment {
		failed_list,
		..Judgment::without_unit(end, String::new())
	}
}

#[test]
fn only_a_judged_run_without_a_failed_unit_passed() {
	let failed = FailedUnit {
		failure: Failure::default(),
		group: Arc::default(),
		is_proven: true,
		subject: Subject::Project,
	};
	let breakage = Breakage {
		help: None,
		message: "exit 78".to_owned(),
		missing_program: None,
	};
	assert!(judgment(JudgeEnd::Judged, Vec::new()).passed());
	assert!(!judgment(JudgeEnd::Judged, vec![failed]).passed());
	for end in [
		JudgeEnd::Broken(breakage),
		JudgeEnd::Stopped,
		JudgeEnd::TimedOut,
	] {
		assert!(!judgment(end, Vec::new()).passed());
	}
}

#[test]
fn units_in_doubt_leave_the_judgment() {
	let file = |name: &str| Subject::File(name.into());
	let failed = |name: &str| FailedUnit {
		failure: Failure {
			text: name.to_owned(),
			..Failure::default()
		},
		group: Arc::default(),
		is_proven: true,
		subject: file(name),
	};
	let whole = Judgment {
		passed_list: vec![file("c"), file("d")],
		..judgment(JudgeEnd::Judged, vec![failed("a"), failed("b")])
	};

	let settled = whole.without(&BTreeSet::from([file("a"), file("d"), file("e")]));

	assert_eq!(settled.failed_list, [failed("b")]);
	assert_eq!(settled.failure_list(), [failed("b").failure]);
	assert_eq!(settled.passed_list, [file("c")]);
}

#[test]
fn progress_starts_at_nothing() {
	assert_eq!(
		JudgeProgress::default(),
		JudgeProgress {
			done: 0,
			failed: 0,
			kept: 0,
			total: 0,
		}
	);
}

#[test]
fn units_that_end_join_the_judgment() {
	let failed = FailedUnit {
		failure: Failure::default(),
		group: Arc::default(),
		is_proven: true,
		subject: Subject::File("a".into()),
	};
	let mut known = judgment(JudgeEnd::Judged, Vec::new());
	known.add(UnitEnd::Failed(failed.clone()));
	let passed = |subject: Subject, name_list: &[&str]| UnitEnd::Passed {
		left_out_set: name_list.iter().map(|name| key(name)).collect(),
		subject,
	};
	known.add(passed(Subject::Project, &[]));
	known.add(passed(Subject::Directory("b".into()), &["one"]));

	assert_eq!(known.failed_list, [failed]);
	let folder = Subject::Directory("b".into());
	assert_eq!(known.passed_list, [Subject::Project, folder.clone()]);
	assert_eq!(
		known.left_out_map,
		BTreeMap::from([(folder.clone(), BTreeSet::from([key("one")]))])
	);
	assert_eq!(
		known.subject_iter().collect::<Vec<_>>(),
		[&Subject::File("a".into()), &Subject::Project, &folder]
	);
}
