use std::fmt::{self, Debug, Formatter};
use std::io;
use std::path::Path;

use capture::Capture;
use jiff::Timestamp;
use once::Store;
use setting::Check;
use shell::ShellEnv;

use crate::environment_build::EnvironmentBuild;
use crate::memo::Memo;
use crate::{Caller, CheckEnvironment};

const STORE_FOLDER: &str = "/nix/store";

#[derive(Clone, Copy)]
pub struct EnvironmentSource<'source> {
	pub caller: &'source Caller,
	pub capture: &'source dyn Capture,
	pub is_tracked: &'source (dyn Fn(&Path) -> bool + Sync),
	pub now: Timestamp,
	pub root: &'source Path,
	pub shell: Option<&'source ShellEnv>,
	pub store: &'source Store,
}

impl Debug for EnvironmentSource<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("EnvironmentSource")
			.field("now", &self.now)
			.field("root", &self.root)
			.finish_non_exhaustive()
	}
}

impl EnvironmentSource<'_> {
	pub fn environment(&self, check: &Check) -> io::Result<CheckEnvironment> {
		EnvironmentBuild {
			check,
			source: *self,
			store_folder: Path::new(STORE_FOLDER),
		}
		.environment()
	}

	pub(crate) const fn memo(&self) -> Memo<'_> {
		Memo {
			now: self.now,
			store: self.store,
		}
	}
}
