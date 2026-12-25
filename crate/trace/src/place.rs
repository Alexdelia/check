use std::fmt::{self, Debug, Formatter};
use std::path::Path;

#[derive(Clone, Copy)]
pub struct Place<'place> {
	pub fixed: &'place dyn Fn(&Path) -> bool,
	pub ignored: &'place dyn Fn(&Path) -> bool,
	pub root: &'place Path,
	pub tracked: &'place dyn Fn(&Path) -> Option<String>,
}

impl Debug for Place<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Place")
			.field("root", &self.root)
			.finish_non_exhaustive()
	}
}
