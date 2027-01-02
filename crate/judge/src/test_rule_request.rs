use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::Path;

use capture::StepRunner;
use once::Key;
use rust::TestMemory;
use setting::{Check, TestRule};
use tree::Tree;
use verdict::{JudgeProgress, UnitEnd};

use crate::SuiteOrder;

#[derive(Clone, Copy)]
pub struct TestRuleRequest<'request> {
	pub check: &'request Check,
	pub env_list: &'request [(OsString, OsString)],
	pub environment: &'request str,
	pub force: bool,
	pub identity: Key,
	pub is_stopped: &'request dyn Fn() -> bool,
	pub memory: &'request dyn TestMemory,
	pub order: SuiteOrder<'request>,
	pub progress: &'request dyn Fn(JudgeProgress),
	pub root: &'request Path,
	pub rule: &'request TestRule,
	pub runner: &'request [String],
	pub scratch: &'request Path,
	pub settled: &'request dyn Fn(UnitEnd),
	pub slot: &'request dyn Fn() -> u32,
	pub step: &'request dyn StepRunner,
	pub target_dir: &'request Path,
	pub tree: &'request Tree,
}

impl Debug for TestRuleRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("TestRuleRequest")
			.field("check", &self.check.name)
			.field("force", &self.force)
			.field("identity", &self.identity)
			.field("root", &self.root)
			.field("target_dir", &self.target_dir)
			.finish_non_exhaustive()
	}
}
