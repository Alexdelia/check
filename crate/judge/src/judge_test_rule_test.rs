use std::cell::RefCell;
use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;

use capture::{Captured, StepEnd};
use clock::ManualClock;
use futures::executor::block_on;
use jiff::Timestamp;
use once::{Key, KeyEncoder, Store};
use setting::Kind;
use tempfile::TempDir;
use tree::Tree;
use verdict::{JudgeEnd, Judgment, VerdictStore};

use crate::test_support::{FakeTool, check_of, ran_with_error};
use crate::{StoredTestMemory, SuiteOrder, TestRuleRequest, judge_test, judge_test_rule};

const NOW: Timestamp = Timestamp::constant(1_700_000_000, 0);
const SETTING: &str = "[check.test]\n";

fn judged(setting: &str, tool: &FakeTool<'_>) -> Judgment {
	let folder = TempDir::new().unwrap();
	let check = check_of(setting);
	let Kind::Test(rule) = &check.kind else {
		panic!("{kind:?}", kind = check.kind);
	};
	let request = TestRuleRequest {
		check: &check,
		env_list: &[(OsString::from("TOKEN"), OsString::from("hunter2"))],
		environment: "",
		force: false,
		identity: key(),
		is_stopped: &|| false,
		memory: &memory(folder.path()),
		order: SuiteOrder::default(),
		progress: &|_| {},
		root: folder.path(),
		rule,
		runner: &["runner".to_owned()],
		scratch: folder.path(),
		settled: &|_| {},
		slot: &|| 1,
		step: tool,
		target_dir: &folder.path().join("target"),
		tree: &Tree::from_entry_list(Vec::new()),
	};
	assert!(!format!("{request:?}").contains("hunter2"));
	let judgment = block_on(judge_test_rule(&request));
	let whole = block_on(judge_test(&request));
	assert_eq!(whole.judgment.end, judgment.end);
	assert_eq!(whole.unkeyed_input_list, Vec::<&Path>::new());
	judgment
}

fn key() -> Key {
	KeyEncoder::new("identity", 1).key()
}

fn memory(folder: &Path) -> StoredTestMemory {
	let store = Store::open_with_clock(&folder.join("cache"), Arc::new(ManualClock::at(NOW)));
	StoredTestMemory {
		memory: RefCell::new(
			VerdictStore::new(store.clone())
				.memory(&key(), None)
				.unwrap(),
		),
		now: NOW,
		profile: folder.join("profile"),
		store,
	}
}

#[test]
fn step_without_a_verdict_never_passes() {
	for (end, expected) in [
		(StepEnd::Stopped, JudgeEnd::Stopped),
		(StepEnd::TimedOut(Captured::default()), JudgeEnd::TimedOut),
	] {
		let judgment = judged(SETTING, &FakeTool::new(|_| end.clone()));
		assert_eq!(judgment.passed_list, []);
		assert_eq!(judgment.end, expected);
	}
	for end in [ran_with_error(None, ""), ran_with_error(Some(0_i32), "cut")] {
		let judgment = judged(SETTING, &FakeTool::new(|_| end.clone()));
		assert_eq!(judgment.passed_list, []);
		assert!(!judgment.passed());
		assert!(judgment.failed_list.iter().all(|unit| !unit.is_proven));
	}
}

#[test]
fn program_that_does_not_start_is_named() {
	let judgment = judged(
		SETTING,
		&FakeTool::new(|_| StepEnd::NotStarted("gone".to_owned())),
	);
	let JudgeEnd::Broken(breakage) = judgment.end else {
		panic!("{judgment:#?}");
	};
	assert_eq!(breakage.missing_program.as_deref(), Some("cargo"));
}

#[test]
fn folder_of_the_check_reaches_cargo() {
	let tool = FakeTool::new(|_| StepEnd::Stopped);
	drop(judged(
		"[check.test]\npreset = \"test\"\ndirectory = \"tool\"\n",
		&tool,
	));
	assert!(tool.argv_list()[0].contains("--manifest-path tool/Cargo.toml"));
}
