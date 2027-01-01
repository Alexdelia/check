use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;
use std::time::SystemTime;

pub(crate) type Variable<'caller> = &'caller (dyn Fn(&str) -> Option<OsString> + Sync);

pub struct ListingMemory<'caller> {
	pub folder: PathBuf,
	pub now: &'caller (dyn Fn() -> SystemTime + Sync),
	pub variable: Variable<'caller>,
}

impl Debug for ListingMemory<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("ListingMemory")
			.field("folder", &self.folder)
			.finish_non_exhaustive()
	}
}
