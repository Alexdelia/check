use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};

use once::Key;
use tree::Tree;

use crate::{CoverageFloor, EndedTest};

pub struct TestRequest<'request> {
	pub argument_list: &'request [String],
	pub config: Option<&'request Path>,
	pub coverage: Option<CoverageFloor>,
	pub document: &'request dyn Fn(&Path) -> bool,
	pub ended: &'request dyn Fn(EndedTest),
	pub env_list: &'request [(OsString, OsString)],
	pub environment: &'request str,
	pub force: bool,
	pub identity: Key,
	pub input: &'request dyn Fn(&Path) -> bool,
	pub is_stopped: &'request dyn Fn() -> bool,
	pub outside_list: &'request [PathBuf],
	pub profile: Option<&'request str>,
	pub root: &'request Path,
	pub runner: &'request [String],
	pub scratch: &'request Path,
	pub slot: &'request dyn Fn() -> u32,
	pub target_dir: &'request Path,
	pub tree: &'request Tree,
}

impl Debug for TestRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("TestRequest")
			.field("argument_list", &self.argument_list)
			.field("config", &self.config)
			.field("coverage", &self.coverage)
			.field("force", &self.force)
			.field("identity", &self.identity)
			.field("profile", &self.profile)
			.field("root", &self.root)
			.field("runner", &self.runner)
			.field("scratch", &self.scratch)
			.field("target_dir", &self.target_dir)
			.finish_non_exhaustive()
	}
}

impl TestRequest<'_> {
	pub(crate) fn slot_count(&self) -> u32 {
		(self.slot)().max(1)
	}

	pub(crate) fn variable(&self, name: &str) -> Option<&OsString> {
		self.env_list
			.iter()
			.rev()
			.find(|entry| entry.0 == name)
			.map(|entry| &entry.1)
	}
}
