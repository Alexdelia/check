use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

use capture::Capture;
use environment::Caller;

use crate::CacheFolder;

#[derive(Clone)]
pub struct Host<'host> {
	pub cache: CacheFolder,
	pub caller: &'host Caller,
	pub capture: &'static dyn Capture,
	pub notice: &'host dyn Fn(&str),
	pub running: Option<PathBuf>,
}

impl Debug for Host<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Host")
			.field("cache", &self.cache)
			.field("running", &self.running)
			.finish_non_exhaustive()
	}
}
