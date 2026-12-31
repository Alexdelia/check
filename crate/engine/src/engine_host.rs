use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;
use std::time::Duration;

use capture::Capture;
use environment::Caller;
use workspace::CacheFolder;

#[derive(Clone, Copy)]
pub struct EngineHost<'host> {
	pub cache: &'host CacheFolder,
	pub caller: &'host Caller,
	pub capture: &'static dyn Capture,
	pub has_terminal: bool,
	pub open_file_limit: Option<u32>,
	pub running: Option<&'host PathBuf>,
	pub started: Duration,
}

impl Debug for EngineHost<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("EngineHost")
			.field("cache", &self.cache)
			.field("has_terminal", &self.has_terminal)
			.field("open_file_limit", &self.open_file_limit)
			.field("running", &self.running)
			.field("started", &self.started)
			.finish_non_exhaustive()
	}
}
