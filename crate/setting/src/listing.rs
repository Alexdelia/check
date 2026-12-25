use std::fmt::{self, Debug, Formatter};
use std::path::Path;

type ReadList<'project> = &'project dyn Fn(&[&Path]) -> Vec<Option<Vec<u8>>>;

#[derive(Clone, Copy)]
pub struct Listing<'project> {
	pub path_list: &'project [&'project Path],
	pub read_list: ReadList<'project>,
}

impl Debug for Listing<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Listing")
			.field("path_list", &self.path_list)
			.finish_non_exhaustive()
	}
}
