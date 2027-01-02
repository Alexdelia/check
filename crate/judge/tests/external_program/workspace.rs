use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use capture::StepRunner;
use clock::ManualClock;
use futures::executor::block_on;
use jiff::Timestamp;
use judge::{StoredTestMemory, SuiteOrder, TestJudgment, TestRuleRequest, judge_test};
use once::{Key, KeyEncoder, Store};
use setting::Kind;
use tempfile::TempDir;
use tree::plain_tree;
use verdict::{JudgeEnd, Judgment, Subject, VerdictStore};

use crate::program::{environment, target_runner};
use crate::project::check_of;
use crate::steady_step::SteadyStep;

const FILE_LIST: [(&str, &str); 6] = [
	(
		"Cargo.toml",
		"[package]\nname = \"part\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
	),
	(
		"Cargo.lock",
		"version = 4\n\n[[package]]\nname = \"part\"\nversion = \"0.1.0\"\n",
	),
	("nextest.toml", "[profile.default]\nretries = 0\n"),
	(
		"src/lib.rs",
		"pub fn double(number: u32) -> u32 {\n\tnumber * 2\n}\n\n#[cfg(test)]\nmod double_test;\n",
	),
	(
		"src/double_test.rs",
		"use super::double;\n\n#[test]\nfn doubled() {\n\tassert_eq!(double(4), 8);\n}\n",
	),
	("shared/value", "8\n"),
];
const NOW: Timestamp = Timestamp::constant(1_700_000_000, 0);

#[derive(Debug)]
pub(crate) struct Workspace {
	pub folder: TempDir,
	pub setting: String,
}

impl Workspace {
	pub(crate) fn judge(&self) -> TestJudgment {
		self.judge_with(&SteadyStep::default())
	}

	pub(crate) fn judge_with(&self, step: &dyn StepRunner) -> TestJudgment {
		let root = self.path("project");
		let check = check_of(&self.setting, &root);
		let Kind::Test(rule) = &check.kind else {
			panic!("{kind:?}", kind = check.kind);
		};
		let identity = KeyEncoder::new("external-program", 1).key();
		let scratch = TempDir::new_in(self.folder.path()).unwrap();
		block_on(judge_test(&TestRuleRequest {
			check: &check,
			env_list: &environment(&self.path("home")),
			environment: "",
			force: false,
			identity,
			is_stopped: &|| false,
			memory: &self.memory(&identity),
			order: SuiteOrder::default(),
			progress: &|_| {},
			root: &root,
			rule,
			runner: &[target_runner().to_string_lossy().into_owned()],
			scratch: scratch.path(),
			settled: &|_| {},
			slot: &|| 2,
			step,
			target_dir: &self.path("target"),
			tree: &plain_tree(&root).unwrap(),
		}))
	}

	fn memory(&self, identity: &Key) -> StoredTestMemory {
		let store = Store::open_with_clock(&self.path("cache"), Arc::new(ManualClock::at(NOW)));
		StoredTestMemory {
			memory: RefCell::new(
				VerdictStore::new(store.clone())
					.memory(identity, None)
					.unwrap(),
			),
			now: NOW,
			profile: self.path("profile"),
			store,
		}
	}

	pub(crate) fn new(setting: &str) -> Self {
		let workspace = Self {
			folder: TempDir::new().unwrap(),
			setting: setting.to_owned(),
		};
		fs::create_dir_all(workspace.path("home")).unwrap();
		for (name, content) in FILE_LIST {
			workspace.write(name, content);
		}
		workspace
	}

	fn path(&self, name: &str) -> PathBuf {
		self.folder.path().canonicalize().unwrap().join(name)
	}

	pub(crate) fn write(&self, name: &str, content: &str) {
		let path = self.path("project").join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}
}

pub(crate) fn assert_failed(judgment: &Judgment, is_proven: bool) -> String {
	assert_eq!(judgment.end, JudgeEnd::Judged, "{judgment:#?}");
	assert_eq!(judgment.passed_list, []);
	assert_eq!(judgment.failed_list.len(), 1, "{judgment:#?}");
	let unit = &judgment.failed_list[0];
	assert_eq!(unit.subject, Subject::Project);
	assert_eq!(unit.is_proven, is_proven, "{judgment:#?}");
	unit.failure.finding_list[0].message.clone()
}

pub(crate) fn passed_note(judgment: &Judgment) -> String {
	assert!(judgment.passed(), "{judgment:#?}");
	assert_eq!(judgment.passed_list, [Subject::Project]);
	judgment.note.clone().unwrap()
}
