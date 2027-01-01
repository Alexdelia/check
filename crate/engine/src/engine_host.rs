use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;
use std::time::Duration;

use capture::Capture;
use environment::Caller;
use launcher::FileLimit;
use workspace::CacheFolder;

#[derive(Clone, Copy)]
pub struct EngineHost<'host> {
	pub cache: &'host CacheFolder,
	pub caller: &'host Caller,
	pub capture: &'static dyn Capture,
	pub file_limit: Option<FileLimit>,
	pub has_terminal: bool,
	pub running: Option<&'host PathBuf>,
	pub started: Duration,
}

impl EngineHost<'_> {
	pub(crate) fn lowered_limit(&self) -> Option<OsString> {
		self.file_limit
			.filter(|limit| limit.command < limit.own)
			.map(|limit| limit.word())
	}
}

impl Debug for EngineHost<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("EngineHost")
			.field("cache", &self.cache)
			.field("file_limit", &self.file_limit)
			.field("has_terminal", &self.has_terminal)
			.field("running", &self.running)
			.field("started", &self.started)
			.finish_non_exhaustive()
	}
}
