use std::fmt::{self, Debug, Formatter};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use capture::Capture;
use environment::Caller;

use crate::CacheFolder;

#[derive(Clone)]
pub struct Host<'host> {
	pub cache: CacheFolder,
	pub caller: &'host Caller,
	pub capture: &'static dyn Capture,
	pub has_terminal: bool,
	pub notice: &'host dyn Fn(&str),
	pub pause: &'host dyn Fn() -> io::Result<()>,
	pub running: Option<PathBuf>,
	pub shell_built_after: Option<SystemTime>,
	pub store: &'host Path,
}

impl Debug for Host<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Host")
			.field("cache", &self.cache)
			.field("running", &self.running)
			.finish_non_exhaustive()
	}
}
